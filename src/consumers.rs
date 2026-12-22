use crate::{ERR_BADARG, ERR_BADHANDLE, ERR_BUSY, ERR_DUPLICATE, ERR_EXHAUSTED, ERR_OK};

pub const MAX_CONSUMERS: u16 = 8;

pub struct Consumers {
    bitmap: u8,
}

impl Consumers {
    pub const fn new() -> Self {
        Self { bitmap: 0 }
    }

    pub fn bitmap(&self) -> u16 {
        self.bitmap as u16
    }

    pub fn register(&mut self, requested: u16) -> Result<u16, u16> {
        if requested > MAX_CONSUMERS {
            return Err(ERR_BADARG);
        }
        let id = if requested == 0 {
            let mut found = 0u16;
            for cand in 3..=MAX_CONSUMERS {
                if self.bitmap & (1u8 << (cand - 1)) == 0 {
                    found = cand;
                    break;
                }
            }
            if found == 0 {
                return Err(ERR_EXHAUSTED);
            }
            found
        } else {
            let bit = 1u8 << (requested - 1);
            if self.bitmap & bit != 0 {
                return Err(ERR_DUPLICATE);
            }
            requested
        };
        self.bitmap |= 1u8 << (id - 1);
        Ok(id)
    }

    pub fn is_valid(&self, token: u16) -> bool {
        (1..=MAX_CONSUMERS).contains(&token) && (self.bitmap & (1u8 << (token - 1)) != 0)
    }

    pub fn unregister(&mut self, token: u16, has_resources: bool) -> u16 {
        if !self.is_valid(token) {
            return ERR_BADHANDLE;
        }
        if has_resources {
            return ERR_BUSY;
        }
        self.bitmap &= !(1u8 << (token - 1));
        ERR_OK
    }
}
