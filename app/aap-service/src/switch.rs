//! Shared by the inert fault injector and the Windows backend. An inherited
//! driver list is only discovery. Selecting from it can already change the
//! setup class, so re-attest the journal and physical device at both calls.
use crate::{recovery::DriverState as State, Result};
pub(crate) trait Choice {
    fn fresh(&self) -> Result<State>;
    fn select_class(&mut self) -> Result<()>;
    fn install(&mut self) -> Result<()>;
}
pub(crate) fn commit(
    choice: &mut impl Choice,
    from: State,
    inbox: bool,
    verify: impl Fn() -> Result<()>,
) -> Result<()> {
    use State::*;
    if !(matches!(from, Original | Bridge | StoppedBridge)
        || (inbox && matches!(from, UsbClassOnly | BluetoothClassOnly)))
    {
        return Err("unrecognised starting binding");
    }
    if choice.fresh()? != from {
        return Err("driver changed during discovery");
    }
    verify()?;
    if inbox {
        choice.select_class()?;
        // Re-read the actual devnode even if the type change was deferred.
        let after = choice.fresh()?;
        if from != Original && after == Original {
            // A matching, started original is already back. Do not reinstall it.
            return verify();
        }
        let intermediate = if from == Original {
            UsbClassOnly
        } else {
            BluetoothClassOnly
        };
        if after != from && after != intermediate {
            return Err("unexpected binding during class selection");
        }
        verify()?;
    }
    choice.install()
}
