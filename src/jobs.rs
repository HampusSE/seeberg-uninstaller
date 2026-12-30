//! A single job per window. The UI never queues another destructive operation on retry.
use crate::{
    inventory::{self, Program},
    packages::{self, Optional},
    remnants::{self, Candidate, Product, Roots, Scan},
    tweaks::Effect,
    uninstall::{self, Outcome, Plan},
    vault::{self, Receipt},
};
use std::sync::mpsc::{self, Receiver};

pub enum Job {
    Remove(Box<Program>, Plan),
    Scan(Product),
    Quarantine(Vec<Candidate>),
    Finish(Receipt, bool),
    Package(Optional),
    Change(Effect, bool),
}
pub enum Report {
    Scan(Product, Scan),
    Notice(String, String),
    Staged(usize, usize, String),
}
impl Job {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Remove(..) => "Väntar på avinstalleraren",
            Self::Scan(_) => "Söker efter rester",
            Self::Quarantine(_) => "Flyttar till karantän",
            Self::Finish(_, false) => "Återställer",
            Self::Finish(_, true) => "Raderar permanent",
            Self::Package(_) => "Tar bort Windows-appen",
            Self::Change(..) => "Ändrar inställningen",
        }
    }
    pub fn start(self) -> Receiver<Outcome<Report>> {
        let (send, recv) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(self.run());
        });
        recv
    }
    fn run(self) -> Outcome<Report> {
        let roots = Roots::system();
        match self {
            Self::Remove(program, action) => {
                uninstall::execute(&program, &action)?;
                let product = Product::from(&program);
                let result =
                    remnants::after_removal(&program, &action.exe, &roots, &inventory::load());
                Ok(Report::Scan(product, result))
            }
            Self::Scan(p) => {
                let scan = remnants::scan(&p, &roots, &inventory::load());
                Ok(Report::Scan(p, scan))
            }
            Self::Quarantine(items) => {
                let inventory = inventory::load();
                let mut count = 0;
                let mut error = None;
                for item in &items {
                    match vault::store(&roots, item, &inventory) {
                        Ok(_) => count += 1,
                        Err(e) => {
                            error = Some(format!("{} – {e}", item.display));
                            break;
                        }
                    }
                }
                let text = if let Some(e) = error {
                    format!(
                        "Stoppade vid {e}. Redan flyttade poster kan återställas under Karantän."
                    )
                } else {
                    "Du kan återställa posterna i Karantän. Utrymmet frigörs först när du raderar dem permanent.".into()
                };
                Ok(Report::Staged(count, items.len(), text))
            }
            Self::Finish(receipt, purge) => {
                vault::finish(&roots, &receipt, purge)?;
                Ok(Report::Notice(
                    if purge {
                        "Posten har raderats"
                    } else {
                        "Posten är återställd"
                    }
                    .into(),
                    receipt.address.display(&roots),
                ))
            }
            Self::Package(p) => {
                packages::remove(&p)?;
                Ok(Report::Notice(format!("{} har tagits bort",p.title),"Ändringen gäller ditt konto. Appen kan hämtas igen om den finns kvar i Microsoft Store.".into()))
            }
            Self::Change(e, old) => {
                e.apply(old)?;
                Ok(Report::Notice(
                    format!(
                        "{} är {}",
                        e.title(),
                        if old { "avstängda" } else { "påslagna" }
                    ),
                    "Välj samma rad igen om du vill ändra tillbaka.".into(),
                ))
            }
        }
    }
}
