//! Licence expressions as `Cargo.toml` and `package.json` use them (SPDX, and the older
//! `MIT/Apache-2.0`), and the choice between their alternatives.

/// A parsed expression. `AND` binds tighter than `OR`; parentheses group.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    One(String),
    Any(Vec<Expr>),
    All(Vec<Expr>),
}

/// The ways to satisfy `expression`, each a list of licences that all apply, in the order the
/// expression names them. `X WITH E` stays one licence; so does `X+` (or later).
pub fn options(expression: &str) -> Result<Vec<Vec<String>>, String> {
    let spaced = expression
        .replace('/', " OR ")
        .replace('(', " ( ")
        .replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    let mut parser = Parser { tokens, at: 0 };
    let expr = parser
        .any()
        .and_then(|expr| match parser.peek() {
            None => Ok(expr),
            Some(extra) => Err(format!("unexpected {extra:?}")),
        })
        .map_err(|e| format!("licence expression {expression:?}: {e}"))?;
    let mut out: Vec<Vec<String>> = Vec::new();
    for option in ways(&expr) {
        if !out.contains(&option) {
            out.push(option);
        }
    }
    Ok(out)
}

struct Parser<'a> {
    tokens: Vec<&'a str>,
    at: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.at).copied()
    }

    fn next(&mut self) -> Option<&'a str> {
        let token = self.peek();
        self.at += 1;
        token
    }

    fn any(&mut self) -> Result<Expr, String> {
        self.list("OR", Self::all, Expr::Any)
    }

    fn all(&mut self) -> Result<Expr, String> {
        self.list("AND", Self::one, Expr::All)
    }

    fn list(
        &mut self,
        operator: &str,
        item: fn(&mut Self) -> Result<Expr, String>,
        wrap: fn(Vec<Expr>) -> Expr,
    ) -> Result<Expr, String> {
        let first = item(self)?;
        let mut items = vec![first.clone()];
        while self.peek() == Some(operator) {
            self.at += 1;
            items.push(item(self)?);
        }
        Ok(if items.len() == 1 { first } else { wrap(items) })
    }

    fn one(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some("(") => {
                let inner = self.any()?;
                match self.next() {
                    Some(")") => Ok(inner),
                    _ => Err("missing \")\"".into()),
                }
            }
            None => Err("unexpected end".into()),
            Some(word @ (")" | "AND" | "OR" | "WITH")) => Err(format!("unexpected {word:?}")),
            Some(id) if self.peek() == Some("WITH") => {
                self.at += 1;
                match self.next() {
                    None | Some("(" | ")" | "AND" | "OR" | "WITH") => {
                        Err("missing exception after WITH".into())
                    }
                    Some(exception) => Ok(Expr::One(format!("{id} WITH {exception}"))),
                }
            }
            Some(id) => Ok(Expr::One(id.to_owned())),
        }
    }
}

fn ways(expr: &Expr) -> Vec<Vec<String>> {
    match expr {
        Expr::One(id) => vec![vec![id.clone()]],
        Expr::Any(items) => items.iter().flat_map(ways).collect(),
        Expr::All(items) => items.iter().fold(vec![Vec::new()], |so_far, item| {
            let next = ways(item);
            so_far
                .iter()
                .flat_map(|left| {
                    next.iter().map(move |right| {
                        let mut both = left.clone();
                        both.extend(right.iter().filter(|r| !left.contains(r)).cloned());
                        both
                    })
                })
                .collect()
        }),
    }
}

/// Whether `list` names `licence`; `X+` (or later) is satisfied by X.
pub fn listed(list: &[String], licence: &str) -> bool {
    let exact = licence.strip_suffix('+').unwrap_or(licence);
    list.iter().any(|l| l == licence || l == exact)
}

/// The option we take: every licence in it is on `allowed`, whose order is the preference. An
/// option whose texts all came with the component (`shipped`) goes first, then the one with the
/// fewest licences. `None` when no option is allowed.
pub fn choose(
    options: &[Vec<String>],
    allowed: &[String],
    shipped: impl Fn(&str) -> bool,
) -> Option<Vec<String>> {
    let rank = |licence: &str| {
        let exact = licence.strip_suffix('+').unwrap_or(licence);
        allowed
            .iter()
            .position(|l| l == licence || l == exact)
            .unwrap_or(allowed.len())
    };
    options
        .iter()
        .filter(|option| option.iter().all(|l| listed(allowed, l)))
        .min_by_key(|option| {
            (
                option.iter().filter(|l| !shipped(l)).count(),
                option.len(),
                option.iter().map(|l| rank(l)).sum::<usize>(),
            )
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed() -> Vec<String> {
        ["MIT", "Apache-2.0", "BSD-3-Clause", "ISC"]
            .map(String::from)
            .to_vec()
    }

    fn pick(expression: &str) -> Option<String> {
        choose(&options(expression).unwrap(), &allowed(), |_| true).map(|l| l.join(" AND "))
    }

    #[test]
    fn a_choice_takes_the_first_licence_of_the_allowed_list() {
        assert_eq!(pick("Apache-2.0 OR MIT").as_deref(), Some("MIT"));
        assert_eq!(pick("MIT/Apache-2.0").as_deref(), Some("MIT"));
        assert_eq!(pick("Unlicense OR MIT").as_deref(), Some("MIT"));
        assert_eq!(
            pick("CC0-1.0 OR MIT-0 OR Apache-2.0").as_deref(),
            Some("Apache-2.0")
        );
        assert_eq!(
            pick("Apache-2.0 WITH LLVM-exception OR Apache-2.0").as_deref(),
            Some("Apache-2.0")
        );
    }

    #[test]
    fn and_needs_every_side_and_binds_tighter_than_or() {
        assert_eq!(
            pick("BSD-3-Clause AND MIT").as_deref(),
            Some("BSD-3-Clause AND MIT")
        );
        assert_eq!(pick("MIT AND GPL-3.0-only"), None);
        assert_eq!(
            pick("GPL-3.0-only AND MIT OR ISC").as_deref(),
            Some("ISC"),
            "(GPL AND MIT) OR ISC"
        );
        assert_eq!(
            pick("(MIT OR Apache-2.0) AND ISC").as_deref(),
            Some("MIT AND ISC")
        );
    }

    #[test]
    fn an_unlisted_licence_has_no_choice() {
        assert_eq!(pick("GPL-3.0-only"), None);
        assert_eq!(pick("Apache-2.0 WITH LLVM-exception"), None);
        assert_eq!(pick("MPL-2.0+"), None);
        let mpl = vec!["MPL-2.0".to_owned()];
        assert!(choose(&options("MPL-2.0+").unwrap(), &mpl, |_| true).is_some());
    }

    #[test]
    fn a_text_the_component_ships_beats_the_preferred_licence_without_one() {
        let options = options("MIT OR Apache-2.0").unwrap();
        let taken = choose(&options, &allowed(), |l| l == "Apache-2.0").unwrap();
        assert_eq!(taken, ["Apache-2.0"]);
    }

    #[test]
    fn text_that_is_no_expression_is_an_error() {
        for bad in [
            "",
            "MIT OR",
            "(MIT",
            "MIT Apache-2.0",
            "SEE LICENSE IN LICENSE.md",
            "MIT WITH",
        ] {
            assert!(options(bad).is_err(), "{bad:?}");
        }
    }
}
