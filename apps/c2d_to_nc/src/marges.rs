//! Marges ajoutées autour du débit programmé pour pouvoir brider. Elles servent seulement à
//! préparer le brut et à placer le zéro : les fichiers .nc n'en dépendent pas.

/// Marges en mm. Le débit programmé reste centré, la marge est donc la même des deux côtés.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marges {
    /// à gauche et à droite
    pub h: f64,
    /// devant et derrière
    pub v: f64,
    /// cadenas fermé : les deux marges restent égales
    pub liees: bool,
}

impl Default for Marges {
    fn default() -> Self {
        Self { h: 0.0, v: 0.0, liees: true }
    }
}

impl Marges {
    pub fn set_h(&mut self, mm: f64) {
        self.h = mm.max(0.0);
        if self.liees {
            self.v = self.h;
        }
    }

    pub fn set_v(&mut self, mm: f64) {
        self.v = mm.max(0.0);
        if self.liees {
            self.h = self.v;
        }
    }

    /// Longueur totale du débit saisie, pour une longueur programmée donnée.
    pub fn set_longueur(&mut self, totale: f64, programmee: f64) {
        self.set_h((totale - programmee) / 2.0);
    }

    pub fn set_largeur(&mut self, totale: f64, programmee: f64) {
        self.set_v((totale - programmee) / 2.0);
    }

    /// Ouvre ou ferme le cadenas ; à la fermeture, la marge horizontale fait référence.
    pub fn basculer_cadenas(&mut self) {
        self.liees = !self.liees;
        if self.liees {
            self.v = self.h;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_margins_follow_each_other() {
        let mut m = Marges::default();
        m.set_longueur(230.0, 200.0);
        assert_eq!((m.h, m.v), (15.0, 15.0));
        m.set_largeur(175.0, 155.0);
        assert_eq!((m.h, m.v), (10.0, 10.0));
    }

    #[test]
    fn unlocked_margins_are_independent() {
        let mut m = Marges::default();
        m.basculer_cadenas();
        m.set_h(20.0);
        m.set_v(5.0);
        assert_eq!((m.h, m.v), (20.0, 5.0));
        m.basculer_cadenas();
        assert_eq!((m.h, m.v), (20.0, 20.0));
    }

    #[test]
    fn stock_never_gets_smaller_than_the_project() {
        let mut m = Marges::default();
        m.set_longueur(150.0, 200.0);
        assert_eq!((m.h, m.v), (0.0, 0.0));
        m.set_v(-3.0);
        assert_eq!((m.h, m.v), (0.0, 0.0));
    }
}
