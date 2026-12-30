use clap::{ArgAction, Args};
use std::path::PathBuf;

use crate::parser::serializer::write_to_output;
use crate::parser::ts_parser::{TsDocument, TsParser};
use crate::tr;

#[derive(Args)]
#[command(disable_help_flag = true)]
pub struct SortArgs {
    /// File path to sort translations from.
    #[arg(help = tr!("cli-sort-input"), help_heading = tr!("cli-headers-arguments"))]
    pub input: PathBuf,
    /// If specified, will produce output in a file at a designated location instead of stdout.
    #[arg(short, long, help = tr!("cli-sort-output"), help_heading = tr!("cli-headers-options"))]
    pub output_path: Option<PathBuf>,
    #[arg(short, long, action = ArgAction::Help, help = tr!("cli-help"), help_heading = tr!("cli-headers-options")
    )]
    pub help: Option<bool>,
}

/// Sorts an input TS file by context, then by messages.
/// It will output the result to the output file if specified.
/// Otherwise, will output in stdout.
///
/// ## Windows notes
/// Writing non-UTF-8 characters or non-valid UTF-8 characters to `stdout` may result in an error.
pub fn sort_main(args: &SortArgs) -> Result<(), String> {
    let mut doc = TsParser::from_file(&args.input).map_err(|err| err.to_string())?;

    sort_document(&mut doc);
    write_to_output(&args.output_path, &doc)
}

/// Sorts the TS document with the following rules:
/// 1. Contexts come before no-context messages.
/// 2. Contexts are ordered by name.
/// 3. Messages are ordered by filename then by line.
fn sort_document(ts_node: &mut TsDocument) {
    let contexts = &mut ts_node.root.contexts;
    contexts.sort();
    contexts.iter_mut().for_each(|context| {
        context.messages.sort();
        context
            .messages
            .iter_mut()
            .for_each(|message| message.locations.sort());
    });
}

#[cfg(test)]
mod sort_test {
    use super::*;
    use crate::commands::test_utils::{
        serialize_to_string, test_file_content_as_string, test_file_content_bytes,
    };
    use crate::logging::initialize_logging;
    use rstest::rstest;

    #[rstest]
    #[case::absolute("example_sort.xml", "example_sort_sorted.xml")]
    #[case::relative(
        "example_sort_relative_locations.xml",
        "example_sort_relative_locations_sorted.xml"
    )]
    fn test_sort_ts_node(#[case] input: &str, #[case] expected: &str) {
        initialize_logging();
        let expected = test_file_content_as_string(expected);
        let input = test_file_content_bytes(input);
        let mut doc = TsParser::from_buffer(input).expect("Parsable");

        sort_document(&mut doc);

        assert_eq!(expected, serialize_to_string(&doc));
    }
}
