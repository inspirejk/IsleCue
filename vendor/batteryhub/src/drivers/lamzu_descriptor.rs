use std::{collections::HashMap,sync::{Mutex,OnceLock},time::{Instant,Duration}};
use crate::hid::{self,HidColl};
use super::lamzu_identity;
static NAMES:OnceLock<Mutex<HashMap<String,(Instant,String)>>>=OnceLock::new();
pub fn name(vid:u16,pid:u16,colls:&[HidColl])->Option<String>{
 if !lamzu_identity::known_lamzu(vid,pid){return None}
 let path=&colls.first()?.path;
 let mut cache=NAMES.get_or_init(Default::default).lock().unwrap_or_else(|e|e.into_inner());
 if let Some((at,name))=cache.get(path){if at.elapsed()<Duration::from_secs(60){return (!name.is_empty()).then(||name.clone())}}
 let desc=colls.iter().map(hid::product_string).find(|s|lamzu_identity::descriptor_model(s).is_some()).unwrap_or_else(||hid::product_string(&colls[0]));
 let found=lamzu_identity::resolve(vid,pid,&desc).unwrap_or("").to_owned();
 if cache.len()>=128{cache.clear();}
 cache.insert(path.clone(),(Instant::now(),found.clone()));
 (!found.is_empty()).then_some(found)
}
