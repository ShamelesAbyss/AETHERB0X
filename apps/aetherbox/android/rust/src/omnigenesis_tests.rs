// SPDX-License-Identifier: Apache-2.0
use super::*;

#[test]
fn first_light_camera_directory_and_replay() {
    let p=ab_android_create(9181,0x309,false);
    assert!(!p.is_null());
    unsafe {
        let act=|op,x,y,v|ab_android_action(p,720,1120,op,x,y,v);
        let save=|ptr| {
            let n=ab_android_save(ptr,ptr::null_mut(),0);
            let mut buf=vec![0;n];
            assert_eq!(ab_android_save(ptr,buf.as_mut_ptr(),n),n);
            buf
        };
        let read=|ptr,key| {
            let n=ab_android_prepare_export(ptr,key);
            assert!((1..32768).contains(&n));
            let mut buf=vec![0;n];
            assert_eq!(ab_android_take_export(ptr,buf.as_mut_ptr(),n),n);
            String::from_utf8(buf).unwrap()
        };
        let bytes=save(p);
        let directory=read(p,8);
        println!("{directory}");
        assert!(directory.contains("-1|"));
        assert_eq!(bytes[14],6);
        assert_eq!(bytes[15],1);
        assert_eq!(act(12,0.,0.,1.),1);
        assert_eq!(act(12,0.,0.,-1.),1);
        assert_eq!(act(11,0.,0.,1.),1);
        assert_eq!(act(3,360.,610.,1.),0);
        assert_eq!(act(6,360.,610.,1.),0);
        assert_eq!(act(2,360.,610.,1.3),1);
        assert_eq!(act(13,0.,0.,2.2),1);
        assert_eq!(save(p),bytes);
        assert!(own(p).unwrap().following.is_some());
        for _ in 0..48 { assert_eq!(act(0,0.,0.,1.),1); }
        let mut f=vec![0.0; MAX_QUADS*16];
        let mut flags=vec![0; MAX_QUADS];
        let count=ab_android_frame(p,720,1120,f.as_mut_ptr(),flags.as_mut_ptr(),MAX_QUADS);
        assert!(count>0);
        let h=own(p).unwrap();
        if let Some(subject)=h.following {
            assert_eq!(h.follow_position(subject),h.camera.unwrap().hit(64,[720,1120],[360.,560.]));
        }
        assert_eq!(act(1,8.,0.,1.),1);
        assert!(own(p).unwrap().following.is_none());
        assert_eq!(act(11,0.,0.,0.),1);
        let journal=save(p);
        let chronicle=read(p,7);
        println!("quads={count} bytes={}\n{chronicle}",journal.len());
        let q=ab_android_reopen(journal.as_ptr(),journal.len());
        assert!(!q.is_null());
        assert_eq!(read(q,7),chronicle);
        assert_eq!(save(q),journal);
        assert_eq!(read(q,8),read(p,8));
        let mut damaged=journal.clone();
        damaged[22]^=1;
        assert!(ab_android_reopen(damaged.as_ptr(),damaged.len()).is_null());
        assert_eq!(save(p),journal);
        assert_eq!(act(0,0.,0.,1.),1);
        assert_eq!(ab_android_action(q,720,1120,0,0.,0.,1.),1);
        assert_eq!(read(q,7),read(p,7));
        ab_android_destroy(q);
        ab_android_destroy(p);
    }
}

#[test]
fn preview_is_reproducible_and_same_seed_has_distinct_preset_geography() {
    for size in [64,96,128] {
        let mut output=vec![0;size*size];
        let mut prev=output.clone();
        for preset in 0..7 {
            let render=|pixels:&mut Vec<u32>| unsafe {ab_android_preview(9181,preset,size as u32,pixels.as_mut_ptr(),pixels.len())};
            assert!(render(&mut output));
            assert_ne!(output,prev);
            assert!(output.iter().all(|v|v>>24==255));
            assert!(render(&mut prev));
            assert_eq!(output,prev);
        }
    }
    assert!(!unsafe{ab_android_preview(0,0,64,ptr::null_mut(),4096)});
    assert!(ab_android_create(9181,0x309,true).is_null());
}
