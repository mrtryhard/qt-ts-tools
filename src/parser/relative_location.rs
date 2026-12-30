//! Support for relative locations.
//!
//! In a TS file, a location without a filename belongs to the last file encountered, and a line
//! starting with `+` or `-` is an offset from the previous line used in that same file. Both depend
//! on the position of the node in the document, so locations are made absolute when parsing and
//! relative again when serializing. The rules are the ones used by Qt Linguist, see:
//! https://github.com/qt/qttools/blob/dev/src/linguist/shared/ts.cpp

use crate::parser::location_node::LocationNode;
use crate::parser::ts_node::TsNode;
use std::collections::HashMap;

/// Tracks the current file and lines while walking through the document.
#[derive(Default)]
struct LocationTracker {
    /// File of the first location of the last message that had one with a filename.
    document_file: Option<String>,
    /// Last file encountered in the current message.
    message_file: Option<String>,
    /// Last line for each file.
    lines: HashMap<Option<String>, i32>,
}

impl LocationTracker {
    fn start_message(&mut self) {
        self.message_file.clone_from(&self.document_file);
    }

    fn set_file(&mut self, filename: &Option<String>, is_first_location: bool) {
        if is_first_location {
            self.document_file.clone_from(filename);
        }
        self.message_file.clone_from(filename);
    }
}

/// Makes all the locations absolute: each has its filename and its actual line number.
/// `TsNode::relative_locations` is set when at least one line was relative.
pub fn resolve_locations(ts_node: &mut TsNode) {
    let mut tracker = LocationTracker::default();

    for message in ts_node.contexts.iter_mut().flat_map(|c| &mut c.messages) {
        tracker.start_message();

        for (index, location) in message.locations.iter_mut().enumerate() {
            if location.filename.as_ref().is_none_or(|f| f.is_empty()) {
                if tracker.message_file.is_some() {
                    location.filename.clone_from(&tracker.message_file);
                }
            } else {
                tracker.set_file(&location.filename, index == 0);
            }

            if location.is_line_relative
                && let Some(offset) = location.line
            {
                let line = tracker.lines.entry(location.filename.clone()).or_default();
                *line = line.saturating_add(offset);
                location.line = Some(*line);
                location.is_line_relative = false;
                ts_node.relative_locations = true;
            }
        }
    }
}

/// Produces the `filename` and `line` attributes of the locations, in document order.
pub struct LocationFormatter {
    relative: bool,
    tracker: LocationTracker,
}

impl LocationFormatter {
    pub fn new(relative: bool) -> Self {
        Self {
            relative,
            tracker: LocationTracker::default(),
        }
    }

    /// Must be called before formatting the locations of a message.
    pub fn start_message(&mut self) {
        self.tracker.start_message();
    }

    /// Returns the filename and the line to write, if any.
    pub fn format<'a>(
        &mut self,
        location: &'a LocationNode,
        is_first_location: bool,
    ) -> (Option<&'a str>, Option<String>) {
        if !self.relative {
            return (
                location.filename.as_deref(),
                location.line.map(|line| line.to_string()),
            );
        }

        let line = location.line.map(|line| {
            let previous = self
                .tracker
                .lines
                .insert(location.filename.clone(), line)
                .unwrap_or_default();
            format!("{:+}", line.saturating_sub(previous))
        });

        if location.filename == self.tracker.message_file {
            return (None, line);
        }

        self.tracker.set_file(&location.filename, is_first_location);
        (location.filename.as_deref(), line)
    }
}

#[cfg(test)]
mod test_relative_location {
    use crate::parser::ts_parser::{TsDocument, TsParser};

    fn parse(messages: &[&str]) -> TsDocument {
        let messages: String = messages
            .iter()
            .map(|locations| format!("<message>{locations}</message>"))
            .collect();
        let raw = format!("<!DOCTYPE TS><TS><context>{messages}</context></TS>");
        TsParser::from_buffer(raw.into_bytes()).expect("Parsable")
    }

    fn locations(doc: &TsDocument) -> Vec<(Option<&str>, Option<i32>)> {
        doc.root.contexts[0]
            .messages
            .iter()
            .flat_map(|message| &message.locations)
            .map(|location| (location.filename.as_deref(), location.line))
            .collect()
    }

    #[test]
    fn test_lines_are_accumulated_per_file() {
        let doc = parse(&[
            r#"<location filename="a.cpp" line="+10"/><location line="+5"/>"#,
            r#"<location filename="b.cpp" line="+3"/>"#,
            r#"<location filename="a.cpp" line="-7"/>"#,
        ]);

        assert!(doc.root.relative_locations);
        assert_eq!(
            locations(&doc),
            vec![
                (Some("a.cpp"), Some(10)),
                (Some("a.cpp"), Some(15)),
                (Some("b.cpp"), Some(3)),
                (Some("a.cpp"), Some(8)),
            ]
        );
    }

    #[test]
    fn test_next_message_uses_file_of_first_location() {
        let doc = parse(&[
            r#"<location filename="a.cpp" line="+10"/><location filename="b.cpp" line="+3"/>"#,
            r#"<location line="+1"/>"#,
        ]);

        assert_eq!(locations(&doc)[2], (Some("a.cpp"), Some(11)));
    }

    #[test]
    fn test_absolute_lines_without_filename() {
        let doc = parse(&[r#"<location filename="a.cpp" line="10"/><location line="5"/>"#]);

        assert!(!doc.root.relative_locations);
        assert_eq!(
            locations(&doc),
            vec![(Some("a.cpp"), Some(10)), (Some("a.cpp"), Some(5))]
        );
    }
}
