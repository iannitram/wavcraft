//! Bounded looping block rendering implementation for [`Preview`].

use std::io;

use super::engine::Preview;
use crate::store::BLOCK_FRAMES;

impl<'a> Preview<'a> {
    /// Fill at most [`BLOCK_FRAMES`] frames per channel, wrapping at the selection end.
    pub fn render(&mut self, output: &mut [&mut [f32]]) -> io::Result<()> {
        let channels = self.doc.channel_count();
        if output.len() != channels {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{} buffers for {} channels", output.len(), channels)));
        }
        let frames = output.first().map_or(0, |s| s.len());
        if output.iter().any(|s| s.len() != frames) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "output buffers differ in length"));
        }
        if frames > BLOCK_FRAMES {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{frames} frames: at most {BLOCK_FRAMES} per call")));
        }
        if frames == 0 {
            return Ok(());
        }
        let mut done = 0;
        while done < frames {
            let mut at = self.cursor;
            if at == self.range.end {
                at = self.range.start;
                self.cursor = at;
                self.begin_run()?;
            }
            let seg = (self.range.end - at).min((frames - done) as u64) as usize;
            let mut input = Vec::with_capacity(self.active.len());
            for &ch in &self.active {
                let mut buf = vec![0.0; seg];
                if self.doc.read(ch, at, &mut buf)? != seg {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
                }
                input.push(buf);
            }
            let input_refs: Vec<&[f32]> = input.iter().map(Vec::as_slice).collect();
            let mut out_refs: Vec<&mut [f32]> = Vec::with_capacity(self.active.len());
            let mut rest: &mut [&mut [f32]] = output;
            for ch in 0..channels {
                let (head, tail) = rest.split_at_mut(1);
                rest = tail;
                if self.active.contains(&ch) {
                    out_refs.push(&mut head[0][done..done + seg]);
                } else {
                    let dst = &mut head[0][done..done + seg];
                    if self.doc.read(ch, at, dst)? != seg {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "document shorter than its length"));
                    }
                }
            }
            match self.run.as_mut() {
                Some(run) => run.process(at, &input_refs, &mut out_refs)?,
                None => self.effect.process(&self.params, at, &input_refs, &mut out_refs)?,
            }
            if self.bypass {
                for (o, i) in out_refs.iter_mut().zip(&input_refs) {
                    o.copy_from_slice(i);
                }
            }
            self.cursor += seg as u64;
            done += seg;
        }
        Ok(())
    }
}
