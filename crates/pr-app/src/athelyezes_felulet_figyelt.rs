//! Az Intézőben átnevezett figyelt mappa átvétele a felületen (#1021).

use crate::felulet::Kezelo;
use crate::munkasok::gyoker_kovetes::FigyeltRendezes;
use crate::AppWindow;

impl Kezelo {
    /// A háttérszál rendezte az átnevezett figyelt mappát; a felület a saját útjait vezeti át.
    pub(in crate::felulet) fn figyelt_rendezes(
        &mut self,
        app: &AppWindow,
        rendezes: FigyeltRendezes,
    ) {
        match rendezes {
            FigyeltRendezes::IndulasiGyoker(gyoker) => {
                self.importalas.gyokeret_beallit(&gyoker);
                self.gyoker = gyoker;
            }
            FigyeltRendezes::Athelyezve(kesz) => self.mappa_athelyezve(app, *kesz),
            FigyeltRendezes::Kivetve { regi, uj } => {
                if self.gyoker == regi {
                    self.gyoker = uj;
                }
                self.oldalsav_kezelo
                    .borrow_mut()
                    .figyelt_kivetve(app, &regi);
            }
        }
    }
}

#[cfg(test)]
#[path = "athelyezes_felulet_figyelt_tesztek.rs"]
mod tesztek_1021;
