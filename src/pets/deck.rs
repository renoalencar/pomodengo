//! Frases em ordem aleatória: um baralho que só é embaralhado de novo quando acaba.

#[derive(Default)]
pub struct Deck {
    left: Vec<String>,
    last: String,
}

impl Deck {
    /// Próxima frase de `list`, que pode ter mudado desde a última vez. Lista vazia = nenhuma frase.
    pub fn next(&mut self, list: &[String]) -> String {
        self.left.retain(|p| list.contains(p));
        if self.left.is_empty() {
            self.left = list.to_vec();
            fastrand::shuffle(&mut self.left);
            if self.left.len() > 1 && self.left.last() == Some(&self.last) {
                let p = self.left.pop().unwrap_or_default();
                self.left.insert(0, p); // a última do baralho anterior não abre o novo
            }
        }
        self.last = self.left.pop().unwrap_or_default();
        self.last.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_phrase_repeats_before_all_have_been_shown() {
        let list: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
        for _ in 0..200 {
            let mut d = Deck::default();
            let seq: Vec<String> = (0..12).map(|_| d.next(&list)).collect();
            for round in seq.chunks(4) {
                let mut r = round.to_vec();
                r.sort();
                assert_eq!(r, list);
            }
            assert!(seq.windows(2).all(|w| w[0] != w[1]));
        }
    }
    #[test]
    fn follows_edits_and_accepts_an_empty_list() {
        let mut d = Deck::default();
        d.next(&["a".into(), "b".into(), "c".into()]);
        assert_eq!(d.next(&["x".into()]), "x");
        assert_eq!(d.next(&[]), "");
    }
}
