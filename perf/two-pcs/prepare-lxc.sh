#!/usr/bin/env bash
# Prepares a Debian container from which a Claude session drives the two
# test PCs (docs/testing/DEUX-PC.md). Run as root, in a container that
# serves nothing else: it writes the container's firewall.
set -euo pipefail

readonly USER_NAME=zyr
readonly REPO=https://github.com/Victor-root/ZyrDesk
readonly RAW=https://raw.githubusercontent.com/Victor-root/ZyrDesk/develop
readonly RULES=/etc/nftables.conf
readonly OURS="# Written by ZyrDesk's prepare-lxc.sh"

t() {
  case "${LC_ALL:-${LANG:-}}" in
    en*) printf '%s' "$2" ;;
    *) printf '%s' "$1" ;;
  esac
}
say() { printf '\n==> %s\n' "$1"; }
fail() { printf '%s\n' "$1" >&2; exit 1; }
as_user() { runuser -l "$USER_NAME" -c "$1"; }

usage() { fail "$(t 'Usage : prepare-lxc.sh IP_DU_PC_A IP_DU_PC_B' 'Usage: prepare-lxc.sh IP_OF_PC_A IP_OF_PC_B')"; }

is_ipv4() {
  local part parts
  [[ $1 =~ ^[0-9]+(\.[0-9]+){3}$ ]] || return 1
  IFS=. read -ra parts <<< "$1"
  for part in "${parts[@]}"; do ((10#$part <= 255)) || return 1; done
}

[[ $# -eq 2 ]] || usage
readonly PC_A=$1 PC_B=$2
is_ipv4 "$PC_A" || usage
is_ipv4 "$PC_B" || usage
[[ $EUID -eq 0 ]] || fail "$(t 'À lancer en root.' 'Run this as root.')"
[[ -r /etc/debian_version ]] || fail "$(t 'Il faut un Debian.' 'This needs a Debian.')"

say "$(t 'Outils' 'Tools')"
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -y -q ca-certificates curl git gh openssh-client nftables iproute2 \
  iputils-ping tmux python3 xz-utils make gcc g++ nasm pkg-config cmake patch \
  mingw-w64 nsis

# An ordinary account: what the session runs cannot touch the firewall
# below.
if ! id "$USER_NAME" > /dev/null 2>&1; then
  useradd --create-home --shell /bin/bash "$USER_NAME"
fi

say "$(t 'Clé SSH' 'SSH key')"
as_user 'mkdir -p -m 700 .ssh && { [ -f .ssh/id_ed25519 ] || ssh-keygen -q -t ed25519 -N "" -C zyrdesk-bench -f .ssh/id_ed25519; }'

say "Rust"
as_user '[ -x .cargo/bin/cargo ] || curl -fsSL https://sh.rustup.rs | sh -s -- -y'
as_user '. .cargo/env && rustup update stable && rustup target add x86_64-pc-windows-gnu'

say "Claude Code"
as_user '[ -x .local/bin/claude ] || curl -fsSL https://claude.ai/install.sh | bash'

say "ZyrDesk"
as_user "[ -d ZyrDesk ] || git clone --branch develop $REPO ZyrDesk"

# The Internet and the two PCs, and nothing else of the home network.
say "$(t 'Pare-feu' 'Firewall')"
resolvers_4=() resolvers_6=()
while read -r address; do
  if [[ $address == *:* ]]; then
    resolvers_6+=("${address%%%*}")
  else
    resolvers_4+=("$address")
  fi
done < <(awk '$1 == "nameserver" { print $2 }' /etc/resolv.conf)
allow_resolvers() {
  local family=$1 address
  shift
  for address in "$@"; do
    printf '    %s daddr %s meta l4proto { tcp, udp } th dport 53 accept\n' "$family" "$address"
  done
}
if [[ -f $RULES ]] && ! grep -qF "$OURS" "$RULES"; then
  cp "$RULES" "$RULES.before-zyrdesk"
fi
cat > "$RULES" << EOF
#!/usr/sbin/nft -f
$OURS
flush ruleset
table inet bench {
  chain output {
    type filter hook output priority filter; policy accept;
    oif lo accept
    ct state established,related accept
$(allow_resolvers ip "${resolvers_4[@]}")
$(allow_resolvers ip6 "${resolvers_6[@]}")
    udp sport 68 udp dport 67 accept
    meta l4proto ipv6-icmp accept
    ip daddr { $PC_A, $PC_B } accept
    ip daddr { 10.0.0.0/8, 100.64.0.0/10, 169.254.0.0/16, 172.16.0.0/12, 192.168.0.0/16 } reject
    # The home network's IPv6 addresses look like anybody's.
    meta nfproto ipv6 reject
  }
}
EOF
nft -c -f "$RULES"
systemctl enable --now nftables.service
systemctl reload nftables.service

here=$(ip -4 route get "$PC_A" | sed -n 's/.* src \([0-9.]*\).*/\1/p')
key=$(cut -d' ' -f1,2 "/home/$USER_NAME/.ssh/id_ed25519.pub")
say "$(t 'Prêt.' 'Ready.')"
printf '%s\n\n' "$(t 'Sur chacun des deux PC, dans PowerShell ouvert en administrateur, coller cette ligne :' 'On each of the two PCs, in PowerShell opened as an administrator, paste this line:')"
printf "& ([scriptblock]::Create((irm %s/perf/two-pcs/prepare-pc.ps1))) -Container %s -Key '%s'\n\n" "$RAW" "$here" "$key"
