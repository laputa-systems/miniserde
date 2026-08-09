use alloc::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use alloc::vec::Vec;
use core::mem::{align_of, size_of};
use core::ptr::{self, NonNull};

pub struct Arena {
    chunks: Vec<Chunk>,
    drops: Vec<DropEntry>,
    next_capacity: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Mark {
    chunk: usize,
    offset: usize,
    drops: usize,
}

struct Chunk {
    ptr: NonNull<u8>,
    layout: Layout,
    offset: usize,
}

struct DropEntry {
    ptr: NonNull<u8>,
    drop: unsafe fn(*mut u8),
}

impl Arena {
    pub fn new(capacity: usize) -> Self {
        Self {
            chunks: Vec::new(),
            drops: Vec::new(),
            next_capacity: capacity.saturating_div(4).max(1024),
        }
    }

    pub fn alloc<T>(&mut self, value: T) -> &mut T {
        let mut ptr = self.alloc_raw::<T>();
        unsafe {
            ptr::write(ptr.as_ptr(), value);
        }
        self.drops.push(DropEntry {
            ptr: ptr.cast(),
            drop: drop_value::<T>,
        });
        unsafe { ptr.as_mut() }
    }

    pub(crate) fn mark(&self) -> Mark {
        match self.chunks.last() {
            Some(chunk) => Mark {
                chunk: self.chunks.len() - 1,
                offset: chunk.offset,
                drops: self.drops.len(),
            },
            None => Mark {
                chunk: usize::MAX,
                offset: 0,
                drops: self.drops.len(),
            },
        }
    }

    pub(crate) fn rewind(&mut self, mark: Mark) {
        while self.drops.len() > mark.drops {
            let entry = self.drops.pop().unwrap();
            unsafe { (entry.drop)(entry.ptr.as_ptr()) };
        }

        if mark.chunk == usize::MAX {
            for chunk in &mut self.chunks {
                chunk.offset = 0;
            }
        } else {
            self.chunks[mark.chunk].offset = mark.offset;
            for chunk in &mut self.chunks[mark.chunk + 1..] {
                chunk.offset = 0;
            }
        }
    }

    fn alloc_raw<T>(&mut self) -> NonNull<T> {
        let size = size_of::<T>().max(1);
        let align = align_of::<T>();
        if let Some(offset) = self
            .chunks
            .last_mut()
            .and_then(|chunk| chunk.reserve(size, align))
        {
            let chunk = self.chunks.last_mut().unwrap();
            let ptr = unsafe { chunk.ptr.as_ptr().add(offset) };
            return unsafe { NonNull::new_unchecked(ptr.cast()) };
        }

        self.add_chunk(size, align);
        let chunk = self.chunks.last_mut().unwrap();
        let offset = chunk.reserve(size, align).unwrap();
        let ptr = unsafe { chunk.ptr.as_ptr().add(offset) };
        unsafe { NonNull::new_unchecked(ptr.cast()) }
    }

    fn add_chunk(&mut self, size: usize, align: usize) {
        let capacity = self.next_capacity.max(size.saturating_add(align - 1));
        let layout = Layout::from_size_align(capacity, align).unwrap();
        let ptr = unsafe { alloc(layout) };
        let ptr = match NonNull::new(ptr) {
            Some(ptr) => ptr,
            None => handle_alloc_error(layout),
        };
        self.chunks.push(Chunk {
            ptr,
            layout,
            offset: 0,
        });
        self.next_capacity = self.next_capacity.saturating_mul(2);
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        for entry in self.drops.drain(..).rev() {
            unsafe { (entry.drop)(entry.ptr.as_ptr()) };
        }
        for chunk in self.chunks.drain(..) {
            unsafe { dealloc(chunk.ptr.as_ptr(), chunk.layout) };
        }
    }
}

impl Chunk {
    fn reserve(&mut self, size: usize, align: usize) -> Option<usize> {
        if self.layout.align() < align {
            return None;
        }
        let offset = align_up(self.offset, align)?;
        let end = offset.checked_add(size)?;
        if end > self.layout.size() {
            return None;
        }
        self.offset = end;
        Some(offset)
    }
}

fn align_up(value: usize, align: usize) -> Option<usize> {
    value
        .checked_add(align - 1)
        .map(|value| value & !(align - 1))
}

unsafe fn drop_value<T>(ptr: *mut u8) {
    unsafe { ptr::drop_in_place(ptr.cast::<T>()) };
}
