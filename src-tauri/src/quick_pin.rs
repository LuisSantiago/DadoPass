use crate::vault::{self,R};
use chacha20poly1305::{aead::{Aead,KeyInit,Payload},XChaCha20Poly1305,XNonce};
use rand::{rngs::OsRng,RngCore};
use zeroize::{ZeroizeOnDrop,Zeroizing};

// This wrapped vault key exists only in process memory, never on disk.
#[derive(ZeroizeOnDrop)]
pub struct QuickPin { salt:[u8;16], vault_salt:[u8;16], nonce:[u8;24], wrapped:Vec<u8>, remaining:u8 }
impl QuickPin {
    pub fn new(pin:&str,key:&[u8;32],vault_salt:[u8;16])->R<Self>{
        if pin.chars().count()<4||pin.chars().count()>128||pin.trim().is_empty(){return Err("invalid_pin".into());}
        let salt=vault::salt();let mut nonce=[0u8;24];OsRng.fill_bytes(&mut nonce);
        let derived=vault::derive(pin,&salt)?;
        let wrapped=XChaCha20Poly1305::new((&*derived).into()).encrypt(XNonce::from_slice(&nonce),Payload{msg:key,aad:&vault_salt}).map_err(|_|"crypto")?;
        Ok(Self{salt,vault_salt,nonce,wrapped,remaining:5})
    }
    pub fn remaining(&self)->u8{self.remaining}
    pub fn unlock(&mut self,pin:&str)->R<(Zeroizing<[u8;32]>,[u8;16])>{
        if self.remaining==0{return Err("pin_disabled".into());}
        self.remaining-=1;
        let derived=vault::derive(pin,&self.salt)?;
        let plain=Zeroizing::new(XChaCha20Poly1305::new((&*derived).into()).decrypt(XNonce::from_slice(&self.nonce),Payload{msg:&self.wrapped,aad:&self.vault_salt}).map_err(|_|"wrong_pin")?);
        let key:[u8;32]=plain.as_slice().try_into().map_err(|_|"crypto")?;
        self.remaining=5;Ok((Zeroizing::new(key),self.vault_salt))
    }
}
#[cfg(test)]
mod tests{
    #[test]fn quick_pin_limits_attempts(){
        let key=[42;32];let salt=[7;16];let mut pin=super::QuickPin::new("A!23",&key,salt).unwrap();
        assert_eq!(*pin.unlock("A!23").unwrap().0,key);
        for _ in 0..5{assert!(pin.unlock("0000").is_err());}
        assert_eq!(pin.remaining(),0);assert!(pin.unlock("A!23").is_err());
    }
}
