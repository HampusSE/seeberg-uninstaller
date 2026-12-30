//! Documented settings on the current desktop, applied one by one after review.
use crate::uninstall::Outcome;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Windows,
    Controls,
    Menus,
}
pub const EFFECTS: [Effect; 3] = [Effect::Windows, Effect::Controls, Effect::Menus];
impl Effect {
    pub fn title(self) -> &'static str {
        match self {
            Self::Windows => "Fönsteranimationer",
            Self::Controls => "Animationer i appar",
            Self::Menus => "Menyanimationer",
        }
    }
    pub fn detail(self) -> &'static str {
        match self {
            Self::Windows => "Visa en övergång när fönster minimeras och återställs.",
            Self::Controls => "Låt appar som följer Windows inställning animera kontroller.",
            Self::Menus => "Animera menyer när de öppnas i klassiska Windows-appar.",
        }
    }
    pub fn read(self) -> Option<bool> {
        unsafe {
            if self == Self::Windows {
                let mut a = ANIMATIONINFO {
                    cbSize: size_of::<ANIMATIONINFO>() as u32,
                    iMinAnimate: 0,
                };
                return (SystemParametersInfoW(SPI_GETANIMATION, a.cbSize, (&raw mut a).cast(), 0)
                    != 0)
                    .then_some(a.iMinAnimate != 0);
            }
            let action = if self == Self::Controls {
                SPI_GETCLIENTAREAANIMATION
            } else {
                SPI_GETMENUANIMATION
            };
            let mut enabled = 0i32;
            (SystemParametersInfoW(action, 0, (&raw mut enabled).cast(), 0) != 0)
                .then_some(enabled != 0)
        }
    }
    fn write(self, to: bool) -> bool {
        let flags = SPIF_SENDCHANGE | SPIF_UPDATEINIFILE;
        unsafe {
            if self == Self::Windows {
                let mut a = ANIMATIONINFO {
                    cbSize: size_of::<ANIMATIONINFO>() as u32,
                    iMinAnimate: i32::from(to),
                };
                return SystemParametersInfoW(
                    SPI_SETANIMATION,
                    a.cbSize,
                    (&raw mut a).cast(),
                    flags,
                ) != 0;
            }
            let action = if self == Self::Controls {
                SPI_SETCLIENTAREAANIMATION
            } else {
                SPI_SETMENUANIMATION
            };
            SystemParametersInfoW(action, 0, usize::from(to) as *mut _, flags) != 0
        }
    }
    pub fn apply(self, old: bool) -> Outcome<()> {
        change(old, || self.read(), |new| self.write(new))
    }
}
fn change(old: bool, read: impl Fn() -> Option<bool>, write: impl Fn(bool) -> bool) -> Outcome<()> {
    if read() != Some(old) {
        return Err("Inställningen har ändrats. Uppdatera vyn.".into());
    }
    if !write(!old) || read() != Some(!old) {
        return Err("Windows kunde inte bekräfta ändringen.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_without_modification() {
        println!(
            "{} supported switches",
            EFFECTS.iter().filter(|e| e.read().is_some()).count()
        );
    }
    #[test]
    fn can_restore_and_refuses_a_stale_preview() {
        let simulated = std::cell::Cell::new(true);
        let swap = |value| {
            change(
                value,
                || Some(simulated.get()),
                |v| {
                    simulated.set(v);
                    true
                },
            )
        };
        swap(true).unwrap();
        assert!(!simulated.get());
        assert!(swap(true).is_err());
        swap(false).unwrap();
        assert!(simulated.get());
        assert!(change(true, || Some(true), |_| true).is_err());
    }
}
