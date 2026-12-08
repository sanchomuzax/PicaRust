//! A program indítása (#332), a PicasaPy `launch_app` szerint: héj nélkül, a három szabványos
//! csatorna a semmibe megy, és a társított program leválik a PicaRustról. A PicasaPy új
//! munkamenetet nyit (`start_new_session`); ahhoz itt `unsafe` kellene, ezért Unixon új
//! folyamatcsoport van: a PicaRustot indító terminál Ctrl+C-je így sem éri el.

use std::io;
use std::process::{Command, Stdio};

use super::Indito;
use crate::megnyitas_ezzel::Parancs;

pub struct ValodiIndito;

impl Indito for ValodiIndito {
    fn indit(&self, parancs: &Parancs) -> io::Result<()> {
        let (program, argumentumok) = parancs
            .argv
            .split_first()
            .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut folyamat = Command::new(program);
        folyamat
            .args(argumentumok)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        if parancs.uj_munkamenet {
            std::os::unix::process::CommandExt::process_group(&mut folyamat, 0);
        }
        let mut gyerek = folyamat.spawn()?;
        // A befejeződött programot be kell várni, különben zombi marad. Ha a váró szál nem
        // indul el, a program akkor is fut: az indítás sikerült.
        let _ = std::thread::Builder::new()
            .name("tarsitas-varo".into())
            .spawn(move || {
                let _ = gyerek.wait();
            });
        Ok(())
    }
}

#[cfg(test)]
#[path = "megnyitas_ezzel_inditas_tesztek.rs"]
mod tesztek;
