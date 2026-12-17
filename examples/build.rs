use cortex_m_rt::prelink::MemorySet0;

fn main() {
    MemorySet0::link_sections();
}
