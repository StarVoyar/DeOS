pub const PAGE_SIZE: u64 = 4096;
const MAX_RANGES: usize = 256;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PageRange {
    pub start: u64,
    pub pages: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryError {
    UnalignedAddress,
    OverlappingRegion,
    AddressOverflow,
    RangeCapacityExceeded,
}

#[derive(Clone, Debug)]
pub struct PageAllocator {
    ranges: [PageRange; MAX_RANGES],
    range_count: usize,
    free_pages: u64,
}

impl PageAllocator {
    pub const fn new() -> Self {
        Self {
            ranges: [PageRange { start: 0, pages: 0 }; MAX_RANGES],
            range_count: 0,
            free_pages: 0,
        }
    }

    pub fn add_region(&mut self, start: u64, pages: u64) -> Result<(), MemoryError> {
        if !start.is_multiple_of(PAGE_SIZE) {
            return Err(MemoryError::UnalignedAddress);
        }
        if pages == 0 {
            return Ok(());
        }

        let bytes = pages
            .checked_mul(PAGE_SIZE)
            .ok_or(MemoryError::AddressOverflow)?;
        let end = start
            .checked_add(bytes)
            .ok_or(MemoryError::AddressOverflow)?;
        let insert_at =
            self.ranges[..self.range_count].partition_point(|range| range.start < start);

        let previous_end = insert_at
            .checked_sub(1)
            .map(|index| range_end(self.ranges[index]))
            .transpose()?;
        if previous_end.is_some_and(|previous_end| previous_end > start) {
            return Err(MemoryError::OverlappingRegion);
        }
        if self.range_count > insert_at && self.ranges[insert_at].start < end {
            return Err(MemoryError::OverlappingRegion);
        }

        let merges_previous = previous_end == Some(start);
        let merges_next = self.range_count > insert_at && self.ranges[insert_at].start == end;
        if merges_previous && merges_next {
            let previous = insert_at - 1;
            self.ranges[previous].pages = self.ranges[previous]
                .pages
                .checked_add(pages)
                .and_then(|value| value.checked_add(self.ranges[insert_at].pages))
                .ok_or(MemoryError::AddressOverflow)?;
            self.remove_range(insert_at);
        } else if merges_previous {
            self.ranges[insert_at - 1].pages = self.ranges[insert_at - 1]
                .pages
                .checked_add(pages)
                .ok_or(MemoryError::AddressOverflow)?;
        } else if merges_next {
            self.ranges[insert_at].start = start;
            self.ranges[insert_at].pages = self.ranges[insert_at]
                .pages
                .checked_add(pages)
                .ok_or(MemoryError::AddressOverflow)?;
        } else {
            if self.range_count == MAX_RANGES {
                return Err(MemoryError::RangeCapacityExceeded);
            }
            self.ranges
                .copy_within(insert_at..self.range_count, insert_at + 1);
            self.ranges[insert_at] = PageRange { start, pages };
            self.range_count += 1;
        }

        self.free_pages = self
            .free_pages
            .checked_add(pages)
            .ok_or(MemoryError::AddressOverflow)?;
        Ok(())
    }

    pub fn allocate_page(&mut self) -> Option<u64> {
        if self.range_count == 0 {
            return None;
        }

        let index = self.range_count - 1;
        let range = &mut self.ranges[index];
        let address = range.start + (range.pages - 1) * PAGE_SIZE;
        range.pages -= 1;
        self.free_pages -= 1;
        if range.pages == 0 {
            self.range_count -= 1;
        }
        Some(address)
    }

    pub fn free_page(&mut self, address: u64) -> Result<(), MemoryError> {
        self.add_region(address, 1)
    }

    pub const fn free_pages(&self) -> u64 {
        self.free_pages
    }

    pub fn ranges(&self) -> &[PageRange] {
        &self.ranges[..self.range_count]
    }

    fn remove_range(&mut self, index: usize) {
        self.ranges.copy_within(index + 1..self.range_count, index);
        self.range_count -= 1;
    }
}

impl Default for PageAllocator {
    fn default() -> Self {
        Self::new()
    }
}

fn range_end(range: PageRange) -> Result<u64, MemoryError> {
    range
        .pages
        .checked_mul(PAGE_SIZE)
        .and_then(|bytes| range.start.checked_add(bytes))
        .ok_or(MemoryError::AddressOverflow)
}

#[cfg(test)]
mod tests {
    use super::{MemoryError, PAGE_SIZE, PageAllocator};

    #[test]
    fn allocations_and_frees_preserve_page_counts() {
        let mut allocator = PageAllocator::new();
        allocator.add_region(0x10_0000, 3).unwrap();
        assert_eq!(allocator.free_pages(), 3);
        assert_eq!(allocator.allocate_page(), Some(0x10_2000));
        assert_eq!(allocator.free_pages(), 2);
        allocator.free_page(0x10_2000).unwrap();
        assert_eq!(allocator.free_pages(), 3);
        assert_eq!(allocator.ranges().len(), 1);
    }

    #[test]
    fn sorted_adjacent_regions_merge_and_overlaps_are_rejected() {
        let mut allocator = PageAllocator::new();
        allocator.add_region(0x20_0000, 2).unwrap();
        allocator.add_region(0x1F_F000, 1).unwrap();
        allocator.add_region(0x20_2000, 1).unwrap();
        assert_eq!(allocator.ranges().len(), 1);
        assert_eq!(allocator.ranges()[0].pages, 4);
        assert_eq!(
            allocator.add_region(0x20_1000, 1),
            Err(MemoryError::OverlappingRegion)
        );
    }

    #[test]
    fn rejects_unaligned_addresses_and_overflow() {
        let mut allocator = PageAllocator::new();
        assert_eq!(
            allocator.add_region(PAGE_SIZE + 1, 1),
            Err(MemoryError::UnalignedAddress)
        );
        assert_eq!(
            allocator.add_region(u64::MAX - PAGE_SIZE + 1, 1),
            Err(MemoryError::AddressOverflow)
        );
        assert_eq!(allocator.free_pages(), 0);
    }
}
