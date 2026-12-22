//! This computer's version, whether a newer one is published, what it
//! changes, and its installation followed to the end.
//!
//! One dialog for all of it, whose words and buttons follow where the
//! service says it stands: nothing is decided here.

use zyr_control::{Stage, Updating};
use zyr_draw::Rect;
use zyr_draw::design;
use zyr_draw::icons;
use zyr_i18n::say;

use super::{Action, PADDING, Shape, callout, framed};
use crate::home::licences::RELEASES;
use crate::home::state::Target;
use crate::home::ui::{Kind, Painter, STEADY, size};
use crate::home::words;
use crate::shell::app::App;

pub fn shape(painter: &Painter) -> Shape {
    let Some(update) = &painter.seen.update else {
        return framed_as(say!("update.title"), None, Vec::new());
    };
    let ours = Some(say!("update.ours", version = update.ours));
    let close = |label| Action::new(label, Kind::Quiet, Target::CloseDialog);
    let main = |label| Action::new(label, Kind::Primary, Target::Confirm);
    match update.stage {
        Stage::ByHand => framed_as(
            say!("update.title"),
            ours,
            vec![
                Action::new(
                    say!("update.see_published"),
                    Kind::Quiet,
                    Target::Link(RELEASES),
                )
                .with_icon(&icons::EXTERNAL),
            ],
        ),
        Stage::Looking => framed_as(
            say!("update.title"),
            ours,
            vec![Action {
                enabled: false,
                ..main(say!("update.look"))
            }],
        ),
        Stage::UpToDate => framed_as(
            say!("update.title"),
            ours,
            vec![main(say!("update.look")).with_icon(&icons::REFRESH)],
        ),
        Stage::Available => framed_as(
            say!("update.version_available", version = update.version),
            ours,
            vec![
                close(say!("update.later")),
                main(say!("update.install")).with_icon(&icons::DOWNLOAD),
            ],
        ),
        Stage::Waiting | Stage::Fetching | Stage::Installing => framed_as(
            say!("update.version_coming", version = update.version),
            ours,
            Vec::new(),
        ),
        Stage::Failed => framed_as(
            say!("update.title"),
            ours,
            vec![main(say!("update.try_again")).with_icon(&icons::REFRESH)],
        ),
    }
}

fn framed_as(title: String, lead: Option<String>, right: Vec<Action>) -> Shape {
    Shape {
        title,
        lead,
        width: 560.0,
        left: Vec::new(),
        right,
    }
}

pub fn draw(painter: &mut Painter, at: Rect) -> f32 {
    let Some(update) = painter.seen.update.clone() else {
        return say_so(painter, at, &say!("update.looking"));
    };
    match update.stage {
        Stage::ByHand => say_so(painter, at, &say!("update.by_hand")),
        Stage::Looking => say_so(painter, at, &say!("update.looking")),
        Stage::UpToDate => say_so(
            painter,
            at,
            &say!("update.up_to_date", when = words::when(update.looked)),
        ),
        Stage::Available => changes(painter, at, &update),
        Stage::Waiting => {
            let told = callout(
                painter,
                (at.left, at.top, size(at).0),
                painter.colours.warning,
                |painter, (left, top, width)| {
                    painter.paragraph(
                        &say!("update.waiting"),
                        painter.body(),
                        painter.colours.text,
                        (left, top, width),
                    )
                },
            );
            told + painter.px(design::SPACE_2)
        }
        Stage::Fetching => {
            let whole = update.bytes.max(1);
            let words = say!(
                "update.fetching",
                here = megabytes(update.here),
                whole = megabytes(update.bytes)
            );
            progress(painter, at, &words, update.here as f32 / whole as f32)
        }
        Stage::Installing => progress(painter, at, &say!("update.installing"), 1.0),
        Stage::Failed => {
            let why = update
                .trouble
                .as_ref()
                .map(zyr_i18n::fact)
                .unwrap_or_default();
            callout(
                painter,
                (at.left, at.top, size(at).0),
                painter.colours.error,
                |painter, (left, top, width)| {
                    painter.paragraph(
                        &why,
                        painter.body(),
                        painter.colours.text,
                        (left, top, width),
                    )
                },
            )
        }
    }
}

fn say_so(painter: &mut Painter, at: Rect, words: &str) -> f32 {
    painter.paragraph(
        words,
        painter.body(),
        painter.colours.text_soft,
        (at.left, at.top, size(at).0),
    )
}

/// What the newer version changes, a line to each, and what installing it
/// does.
fn changes(painter: &mut Painter, at: Rect, update: &Updating) -> f32 {
    let (left, width) = (at.left, size(at).0);
    let mut y = at.top;
    y += painter.paragraph(
        &say!("update.what_it_does", size = megabytes(update.bytes)),
        painter.body(),
        painter.colours.text_soft,
        (left, y, width),
    );
    if update.changes.is_empty() {
        return y - at.top;
    }
    y += painter.px(design::SPACE_4);
    y += painter.paragraph(
        &say!("update.what_changes"),
        painter.body().in_bold(),
        painter.colours.text,
        (left, y, width),
    );
    y += painter.px(design::SPACE_2);
    y += framed(painter, (left, y, width), |painter, (left, top, width)| {
        let pad = painter.px(PADDING);
        let dot = painter.px(5.0);
        let words = left + pad + dot + painter.px(design::SPACE_3);
        let pen = painter.body();
        let line = painter.line(pen);
        let mut y = top + pad;
        for (rank, change) in update.changes.iter().enumerate() {
            if rank > 0 {
                y += painter.px(design::SPACE_2);
            }
            painter.dot(
                (left + pad + dot / 2.0, y + line / 2.0),
                dot,
                painter.colours.accent,
                false,
            );
            y += painter.paragraph(
                change,
                pen,
                painter.colours.text,
                (words, y, left + width - pad - words),
            );
        }
        y + pad - top
    });
    y - at.top
}

/// A bar that fills, over what it is filling with.
fn progress(painter: &mut Painter, at: Rect, words: &str, filled: f32) -> f32 {
    let (left, width) = (at.left, size(at).0);
    let mut y = at.top;
    y += painter.paragraph(
        words,
        painter.body(),
        painter.colours.text,
        (left, y, width),
    );
    y += painter.px(design::SPACE_3);
    let tall = painter.px(8.0);
    let shown = painter.ease(&Target::Update, 2, filled.clamp(0.0, 1.0), STEADY);
    painter.fill(
        Rect::at(left, y, width, tall),
        tall / 2.0,
        painter.colours.surface_3,
    );
    // Never narrower than it is tall: a bar with round ends has no less.
    painter.fill(
        Rect::at(left, y, (width * shown).max(tall), tall),
        tall / 2.0,
        painter.colours.accent,
    );
    y += tall + painter.px(design::SPACE_2);
    y - at.top
}

/// A weight in megabytes, as Windows counts them.
fn megabytes(bytes: u64) -> u64 {
    (bytes + (1 << 19)) >> 20
}

/// Does what the stage calls for: looks again, or installs what was found.
pub fn confirm(app: &App) {
    let stage = crate::home::seen::with(|seen| seen.update.as_ref().map(|update| update.stage));
    let app = app.clone();
    crate::shell::app::spawn(async move {
        let asked = match stage {
            Some(Stage::Available) => crate::shell::updates::install().await,
            Some(Stage::UpToDate | Stage::Failed) => crate::shell::updates::look().await,
            _ => return,
        };
        if let Err(reason) = asked {
            crate::home::state().tell_trouble(&reason);
            crate::home::redraw(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weight_is_said_in_whole_megabytes() {
        assert_eq!(megabytes(0), 0);
        assert_eq!(megabytes(15 << 20), 15);
        assert_eq!(megabytes((15 << 20) + (600 << 10)), 16);
    }
}
