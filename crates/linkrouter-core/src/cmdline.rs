//! Builds Windows command lines.

/// Joins a program and its arguments into one command line, quoted so that
/// the program reads back exactly the same arguments.
///
/// Follows the rules of Microsoft's C runtime: quotes are escaped with a
/// backslash, and backslashes are doubled only in front of a quote.
pub fn build_command_line<S: AsRef<str>>(program: &str, args: &[S]) -> String {
    let mut line = format!("\"{program}\"");
    for arg in args {
        line.push(' ');
        push_quoted(&mut line, arg.as_ref());
    }
    line
}

fn push_quoted(line: &mut String, arg: &str) {
    if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
        line.push_str(arg);
        return;
    }
    line.push('"');
    let mut backslashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                line.extend(std::iter::repeat_n('\\', backslashes + 1));
                backslashes = 0;
            }
            _ => backslashes = 0,
        }
        line.push(c);
    }
    line.extend(std::iter::repeat_n('\\', backslashes));
    line.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_only_when_needed() {
        assert_eq!(
            build_command_line(
                r"C:\Program Files\b.exe",
                &["--profile-directory=Profile 1", "https://example.com/"]
            ),
            r#""C:\Program Files\b.exe" "--profile-directory=Profile 1" https://example.com/"#
        );
        assert_eq!(build_command_line("b.exe", &[""]), r#""b.exe" """#);
    }

    #[test]
    fn escapes_quotes_and_backslashes() {
        assert_eq!(
            build_command_line("b.exe", &[r#"a "b""#]),
            r#""b.exe" "a \"b\"""#
        );
        assert_eq!(
            build_command_line("b.exe", &[r"a b\"]),
            r#""b.exe" "a b\\""#
        );
        assert_eq!(
            build_command_line("b.exe", &[r#"a\"b"#]),
            r#""b.exe" "a\\\"b""#
        );
    }
}
