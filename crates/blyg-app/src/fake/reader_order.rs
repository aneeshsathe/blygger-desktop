//! The blyg's reader order and this computer's copy.

use super::*;

impl FakeBackend {
    // --- reader order --- the blyg's setting and this computer's copy, in
    // memory, gated as LiveBackend's: sent only once the blyg was seen to
    // keep it.
    pub(super) fn reader_order(&self) -> blyg_core::order::ReaderOrder {
        let s = self.lock();
        s.reader_order.local.unwrap_or(s.reader_order.blyg)
    }

    pub(super) fn load_reader_order(&self) -> Result<Option<blyg_core::order::ReaderOrder>> {
        let mut s = self.lock();
        let o = &mut s.reader_order;
        o.served = true;
        o.local = Some(o.blyg);
        Ok(Some(o.blyg))
    }

    pub(super) fn save_reader_order(
        &self,
        order: blyg_core::order::ReaderOrder,
    ) -> Result<blyg_core::order::ReaderOrder> {
        let mut s = self.lock();
        let o = &mut s.reader_order;
        if !o.served {
            o.local = Some(order);
            return Ok(order);
        }
        drop(s);
        self.remote_guard()?;
        let mut s = self.lock();
        let o = &mut s.reader_order;
        if o.fails {
            return Err(blyg_core::CoreError::Other("the blyg didn't answer".into()));
        }
        o.blyg = o.keeps.unwrap_or(order);
        o.local = Some(o.blyg);
        Ok(o.blyg)
    }
}
