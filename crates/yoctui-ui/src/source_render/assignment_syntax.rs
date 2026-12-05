pub(crate) fn toml_source_line(line: &str, palette: &ThemePalette) -> Line<'static> {
    assignment_source_line(line, palette, true)
}

fn assignment_source_line(line: &str, palette: &ThemePalette, toml: bool) -> Line<'static> {
    let mut quote = None;
    let mut escaped = false;
    let mut equals = None;
    let mut comment = line.len();
    for (offset, character) in line.char_indices() {
        if let Some(delimiter) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' && delimiter == '"' {
                escaped = true;
            } else if character == delimiter {
                quote = None;
            }
        } else {
            match character {
                '\'' | '"' => quote = Some(character),
                '#' => {
                    comment = offset;
                    break;
                }
                '=' if equals.is_none() => equals = Some(offset),
                _ => {}
            }
        }
    }
    let (code, comment) = line.split_at(comment);
    let mut spans = Vec::new();
    let indent = code.len() - code.trim_start().len();
    if indent > 0 {
        spans.push(Span::raw(code[..indent].to_owned()));
    }
    let code = &code[indent..];
    let directive = code.split_whitespace().next().filter(|word| {
        !toml
            && matches!(
                *word,
                "inherit"
                    | "inherit_defer"
                    | "include"
                    | "require"
                    | "export"
                    | "addtask"
                    | "deltask"
                    | "part"
                    | "partition"
            )
    });
    let mut start = indent;
    if let Some(directive) = directive {
        spans.push(Span::styled(
            directive.to_owned(),
            palette.role(palette.syntax_keyword, Modifier::BOLD),
        ));
        start += directive.len();
    }
    if toml && code.starts_with('[') {
        spans.push(Span::styled(
            code.to_owned(),
            palette.role(palette.syntax_keyword, Modifier::BOLD),
        ));
    } else if let Some(equals) = equals.filter(|offset| *offset >= start) {
        let before = &line[start..equals];
        let name_len = if toml {
            before.trim_end().len()
        } else {
            before
                .trim_end_matches([' ', '\t', '?', '+', '.', ':'])
                .len()
        };
        spans.push(Span::styled(
            before[..name_len].to_owned(),
            palette.role(palette.syntax_name, Modifier::BOLD),
        ));
        spans.push(Span::styled(
            line[start + name_len..=equals].to_owned(),
            palette.role(palette.syntax_operator, Modifier::BOLD),
        ));
        spans.push(Span::styled(
            line[equals + 1..line.len() - comment.len()].to_owned(),
            palette.role(palette.syntax_value, Modifier::empty()),
        ));
    } else {
        spans.push(Span::raw(
            line[start..line.len() - comment.len()].to_owned(),
        ));
    }
    if !comment.is_empty() {
        spans.push(Span::styled(
            comment.to_owned(),
            palette.role(palette.syntax_comment, Modifier::ITALIC),
        ));
    }
    Line::from(spans)
}
