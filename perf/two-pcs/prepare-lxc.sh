#!/usr/bin/env bash
# Gives a Debian container already in use what it lacks to drive the two
# test PCs (docs/testing/DEUX-PC.md), and prints the line to paste on each.
# It only adds: missing tools, and an SSH key of its own. Run it as the
# account Claude runs under.
set -euo pipefail

readonly RAW=https://raw.githubusercontent.com/Victor-root/ZyrDesk/develop
readonly KEY=$HOME/.ssh/zyrdesk-bench

t() {
  case "${LC_ALL:-${LANG:-}}" in
    en*) printf '%s' "$2" ;;
    *) printf '%s' "$1" ;;
  esac
}
say() { printf '\n==> %s\n' "$1"; }
fail() { printf '%s\n' "$1" >&2; exit 1; }

[[ $# -eq 1 && $1 =~ ^[0-9]+(\.[0-9]+){3}$ ]] ||
  fail "$(t "Usage : prepare-lxc.sh IP_D'UN_DES_PC" 'Usage: prepare-lxc.sh IP_OF_ONE_OF_THE_PCS')"

say "$(t 'Outils' 'Tools')"
missing=()
for package in curl git openssh-client iproute2 iputils-ping python3 xz-utils \
  make gcc g++ nasm pkg-config cmake patch mingw-w64 nsis; do
  [[ $(dpkg-query -W -f='${db:Status-Status}' "$package" 2> /dev/null) == installed ]] ||
    missing+=("$package")
done
if ((${#missing[@]})); then
  printf '%s\n' "${missing[*]}"
  as_root=()
  [[ $EUID -eq 0 ]] || as_root=(sudo)
  "${as_root[@]}" apt-get update -q
  "${as_root[@]}" apt-get install -y -q "${missing[@]}"
fi

say "Rust"
[[ ! -r $HOME/.cargo/env ]] || . "$HOME/.cargo/env"
if ! command -v rustup > /dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y
  . "$HOME/.cargo/env"
fi
rustup target add x86_64-pc-windows-gnu

say "$(t 'Clé SSH' 'SSH key')"
mkdir -p -m 700 "$HOME/.ssh"
[[ -f $KEY ]] || ssh-keygen -q -t ed25519 -N '' -C zyrdesk-bench -f "$KEY"

here=$(ip -4 route get "$1" | sed -n 's/.* src \([0-9.]*\).*/\1/p')
say "$(t 'Prêt.' 'Ready.')"
printf '%s\n\n' "$(t 'Sur chacun des deux PC, dans PowerShell ouvert en administrateur, coller cette ligne :' 'On each of the two PCs, in PowerShell opened as an administrator, paste this line:')"
printf "& ([scriptblock]::Create((irm %s/perf/two-pcs/prepare-pc.ps1))) -Container %s -Key '%s'\n\n" \
  "$RAW" "$here" "$(cut -d' ' -f1,2 "$KEY.pub")"
