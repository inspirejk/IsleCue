// IsleCue extension to BatteryHub: identify LAMZU product names without
// changing the mouse's settings. Manufacturer's public Aurora model catalog:
// https://www.lamzu.net/Config/env-models.json (v1.0.40, checked 2026-12-25).
// Old 3554 receivers are shared across Atlantis, Thorn, Maya and Paro.
// Only explicit names in HID descriptors or confirmed paired identities
// override an ambiguous receiver label.
pub fn known_lamzu(vid:u16,pid:u16)->bool{
    vid==0x37b0 || matches!((vid,pid),(0x3554,0xf50f|0xf510|0xf50d)|(0x373e,0x001c|0x001d|0x001e|0x0016))
}

pub fn descriptor_model(s:&str)->Option<&'static str>{
    let s=s.to_ascii_lowercase().replace(['-','_']," ");
    // Most specific first, so Maya X never degrades to Maya.
    let candidates=[
        ("atlantis og v2 pro","LAMZU Atlantis OG V2 Pro"),
        ("atlantis og champion","LAMZU Atlantis OG Champion"),
        ("atlantis mini pro","LAMZU Atlantis Mini Pro"),
        ("atlantis mini 4k","LAMZU Atlantis Mini 4K"),
        ("atlantis mini (54h20)","LAMZU Atlantis Mini (54H20)"),
        ("atlantis mini(54h20)","LAMZU Atlantis Mini (54H20)"),
        ("atlantis mini","LAMZU Atlantis Mini"),
        ("atlantis og v2","LAMZU Atlantis OG V2"),
        ("atlantis v2","LAMZU Atlantis V2"),
        ("atlantis og","LAMZU Atlantis OG"),
        ("atlantis","LAMZU Atlantis"),
        ("maya x v2","LAMZU Maya X V2"),("mayax v2","LAMZU Maya X V2"),
        ("maya x (54h20)","LAMZU Maya X (54H20)"),("maya x(54h20)","LAMZU Maya X (54H20)"),
        ("maya x (lm20)","LAMZU Maya X (LM20)"),("maya x(lm20)","LAMZU Maya X (LM20)"),
        ("maya x 8k","LAMZU Maya X 8K"),("maya x","LAMZU Maya X"),("mayax","LAMZU Maya X"),
        ("maya m (54h20)","LAMZU Maya M (54H20)"),("maya m(54h20)","LAMZU Maya M (54H20)"),
        ("maya m (lm20)","LAMZU Maya M (LM20)"),("maya m(lm20)","LAMZU Maya M (LM20)"),("maya m","LAMZU Maya M"),
        ("maya 8k","LAMZU Maya 8K"),("maya (54h20)","LAMZU Maya (54H20)"),("maya(54h20)","LAMZU Maya (54H20)"),
        ("maya (lm20)","LAMZU Maya (LM20)"),("maya(lm20)","LAMZU Maya (LM20)"),("maya","LAMZU Maya"),
        ("thorn v2","LAMZU Thorn V2"),("thorn","LAMZU Thorn"),
        ("paro aurora","LAMZU Paro Aurora"),("paro","LAMZU Paro"),
        ("inca v2","LAMZU Inca V2"),("inca","LAMZU Inca"),
        ("tachi lite","LAMZU Tachi Lite"),("tachi","LAMZU Tachi"),
        ("orcus v2","LAMZU Orcus V2"),("orcus","LAMZU Orcus"),
        ("mini(lm20)","LAMZU Mini (LM20)"),("mini (lm20)","LAMZU Mini (LM20)"),
    ];
    candidates.iter().find(|(pattern,_)|s.contains(pattern)).map(|(_,name)|*name)
}

// Product IDs matching a concrete wired mouse in the vendor's table.
pub fn wired_model(vid:u16,pid:u16)->Option<&'static str>{
    Some(match (vid,pid) {
        (0x373e,0x001c)=>"LAMZU Maya X",
        (0x37b0,0x0005)=>"LAMZU Tachi",
        (0x37b0,0x0007)=>"LAMZU Paro Aurora",
        (0x37b0,0x0009)=>"LAMZU Inca",
        (0x37b0,0x0011)=>"LAMZU Maya",
        (0x37b0,0x0017)=>"LAMZU Thorn",
        (0x37b0,0x001c)=>"LAMZU Tachi Lite",
        (0x37b0,0x001f)=>"LAMZU Maya X V2",
        (0x37b0,0x0021)=>"LAMZU Thorn V2",
        (0x37b0,0x0025)=>"LAMZU Atlantis OG Champion",
        (0x37b0,0x0028)=>"LAMZU Atlantis Mini",
        (0x37b0,0x002c)=>"LAMZU Maya M (54H20)",
        (0x37b0,0x0030|0x0040)=>"LAMZU Thorn V2 (54H20)",
        (0x37b0,0x003a)=>"LAMZU Maya X (54H20)",
        (0x37b0,0x003c)=>"LAMZU Maya (54H20)",
        (0x37b0,0x003e)=>"LAMZU Atlantis Mini (54H20)",
        (0x37b0,0x0042)=>"LAMZU Orcus",
        (0x37b0,0x0044)=>"LAMZU Maya X (LM20)",
        (0x37b0,0x0046)=>"LAMZU Mini (LM20)",
        (0x37b0,0x0050)=>"LAMZU Maya (LM20)",
        (0x37b0,0x0052)=>"LAMZU Maya M (LM20)",
        (0x37b0,0x0056)=>"LAMZU Orcus V2 (LM20)",
        (0x37b0,0x0058)=>"LAMZU LX11 (LM20)",
        (0x37b0,0x005a)=>"LAMZU Inca V2 (LM20)",
        _=>return None,
    })
}

// Distinct bundled receiver IDs in the official table. Shared 8K identities
// never imply a concrete paired mouse (even if sold with a particular model).
fn receiver_name(vid:u16,pid:u16)->Option<&'static str>{
    Some(match (vid,pid) {
        (0x3554,0xf50d)=>"LAMZU 1K Receiver",
        (0x3554,0xf510)=>"LAMZU 4K/8K Receiver",
        (0x3554,0xf50f)=>"LAMZU mouse",
        (0x37b0,0x0001|0x000c|0x000e|0x0010|0x0015|0x001b|0x002e|0x0036|0x0048)=>"LAMZU Aurora 8K Receiver",
        (0x37b0,0x0003)=>"LAMZU Aurora 1K Receiver",
        (0x37b0,0x000b)=>"LAMZU Tachi",
        (0x37b0,0x000d)=>"LAMZU Paro Aurora",
        (0x37b0,0x000f)=>"LAMZU Inca",
        (0x37b0,0x0013)=>"LAMZU Maya",
        (0x37b0,0x0019)=>"LAMZU Thorn",
        (0x37b0,0x001e)=>"LAMZU Tachi Lite",
        (0x37b0,0x0023)=>"LAMZU Thorn V2",
        (0x37b0,0x0027)=>"LAMZU Atlantis OG Champion",
        (0x37b0,0x002a|0x002b)=>"LAMZU Atlantis Mini",
        (0x37b0,0x0032)=>"LAMZU Thorn V2 (54H20)",
        (0x37b0,0x003b)=>"LAMZU Maya X (54H20)",
        (0x37b0,0x003f)=>"LAMZU Atlantis Mini (54H20)",
        (0x37b0,0x0054)=>"LAMZU Mini (LM20)",
        (0x373e,0x001d|0x001e)=>"LAMZU Maya X",
        (0x373e,0x0016)=>"LAMZU Maya X V2",
        _=>return None,
    })
}
pub fn resolve(vid:u16,pid:u16,descriptor:&str)->Option<&'static str>{
    if !known_lamzu(vid,pid){return None}
    // 373E is not a Lamzu-exclusive vendor. Require an explicit identifying descriptor.
    if vid==0x373e&&!descriptor.to_ascii_lowercase().contains("lamzu"){return None}
    if let Some(model)=wired_model(vid,pid){
        // Certain revisions must not be reduced to a family label from a USB descriptor.
        if vid==0x37b0&&matches!(pid,0x001f|0x0025|0x002c|0x0030|0x0040|0x003a|0x003c|0x003e|0x0044|0x0046|0x0050|0x0052|0x0056|0x0058|0x005a){return Some(model)}
    }
    descriptor_model(descriptor).or_else(||wired_model(vid,pid)).or_else(||receiver_name(vid,pid))
}
pub fn ambiguous(name:&str)->bool{
    matches!(name,"LAMZU mouse"|"LAMZU 1K Receiver"|"LAMZU 4K/8K Receiver"|"LAMZU Aurora 1K Receiver"|"LAMZU Aurora 8K Receiver")
}
// Read-only pairing status reply from Aurora shared receiver, per
// https://github.com/OpenMouse-Project/mouse-protocol/pull/235 (owner hardware tested).
// Header status A1, payload length >=6, page 0, command 8B. The returned
// wired vendor/product is big-endian in payload bytes 2..6.
pub fn paired_model(reply:&[u8])->Option<&'static str>{
    let f=reply.strip_prefix(&[0]).unwrap_or(reply);
    if f.len()<12||f[0]!=0xa1||f[4]!=0||f[5]!=0x8b||f[3]<6||usize::from(f[3])>f.len()-6{return None}
    let vid=u16::from_be_bytes([f[8],f[9]]);
    let pid=u16::from_be_bytes([f[10],f[11]]);
    wired_model(vid,pid)
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn correct_legacy_descriptors(){
  assert_eq!(resolve(0x3554,0xf510,"LAMZU Atlantis OG V2 PRO 4K Dongle"),Some("LAMZU Atlantis OG V2 Pro"));
  assert_eq!(resolve(0x3554,0xf50f,"LAMZU Atlantis OG V2"),Some("LAMZU Atlantis OG V2"));
  assert_eq!(resolve(0x3554,0xf510,"LAMZU 4K Receiver"),Some("LAMZU 4K/8K Receiver"));
  assert_eq!(resolve(0x3554,0xf50d,"LAMZU 1K Champion Receiver"),Some("LAMZU 1K Receiver"));
  assert_eq!(resolve(0x3554,0xf50f,"COMpx"),Some("LAMZU mouse"));
 }
 #[test]fn catalog_and_shared_ids(){
  assert_eq!(resolve(0x37b0,0x001f,"USB mouse"),Some("LAMZU Maya X V2"));
  assert_eq!(resolve(0x37b0,0x0025,""),Some("LAMZU Atlantis OG Champion"));
  assert_eq!(resolve(0x37b0,0x0007,""),Some("LAMZU Paro Aurora"));
  assert_eq!(resolve(0x37b0,0x0048,"USB Receiver"),Some("LAMZU Aurora 8K Receiver"));
  assert_eq!(resolve(0x37b0,0x0003,""),Some("LAMZU Aurora 1K Receiver"));
  assert_eq!(resolve(0x373e,0x001c,"Other brand mouse"),None);
  assert_eq!(resolve(0x373e,0x001c,"LAMZU Mouse"),Some("LAMZU Maya X"));
  assert_eq!(resolve(0x1234,0x001c,"LAMZU Maya"),None);
 }
 #[test]fn paired_reply_strict(){
  let a=[0,0xa1,0,0,6,0,0x8b,0,0,0x37,0xb0,0,7];
  assert_eq!(paired_model(&a),Some("LAMZU Paro Aurora"));
  assert_eq!(paired_model(&a[1..]),Some("LAMZU Paro Aurora"));
  assert_eq!(paired_model(&a[..11]),None);
  let mut b=a;b[1]=0xa0;assert_eq!(paired_model(&b),None);
  b=a;b[12]=1;assert_eq!(paired_model(&b),None);
  b=a;b[9]=0x12;assert_eq!(paired_model(&b),None);
 }
}
