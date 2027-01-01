# Отрисовка сцены

[Все разделы](README.md)

## [native/hots-render/Cargo.toml](../../../native/hots-render/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/hots-render/src/lib.rs](../../../native/hots-render/src/lib.rs)

Native HotS asset decoding and GPU scene primitives.

Типы и модули <code>m3</code>


## [native/hots-render/src/m3.rs](../../../native/hots-render/src/m3.rs)

Отрисовка сцены

Типы и модули <code>M3Error, SectionReference, M3Header, M3Section, M3Asset, tests</code>

- [L46](../../../native/hots-render/src/m3.rs#L46) <code>pub fn M3Section::probable_stride(&amp;self) -&gt; Option&lt;u64&gt;</code> Вызовы и конструкции <code>then</code>
- [L63](../../../native/hots-render/src/m3.rs#L63) <code>pub fn M3Asset::read&lt;R: Read&gt;(source: &amp;mut R, known_len: u64) -&gt; Result&lt;Self, M3Error&gt;</code> Reads one compressed CASC payload sequentially, then parses its index. This is faster than forcing the archive backend to satisfy distant random seeks while it is still decoding BLTE frames. · Вызовы и конструкции <code>try_from, map_err, Invalid, with_capacity, take, read_to_end</code>
- [L79](../../../native/hots-render/src/m3.rs#L79) <code>pub fn M3Asset::inspect&lt;R: Read + Seek&gt;(source: &amp;mut R) -&gt; Result&lt;Self, M3Error&gt;</code> Reads only the M3 header and index. Geometry and animation sections stay in CASC until &#96;read_section&#96; is called by the renderer. · Вызовы и конструкции <code>seek, End, Invalid, Start, read_exact, try_into</code>
- [L131](../../../native/hots-render/src/m3.rs#L131) <code>pub fn M3Asset::file_len(&amp;self) -&gt; u64</code>
- [L135](../../../native/hots-render/src/m3.rs#L135) <code>pub fn M3Asset::header(&amp;self) -&gt; M3Header</code>
- [L139](../../../native/hots-render/src/m3.rs#L139) <code>pub fn M3Asset::sections(&amp;self) -&gt; &amp;[M3Section]</code>
- [L143](../../../native/hots-render/src/m3.rs#L143) <code>pub fn M3Asset::model_section(&amp;self) -&gt; Option&lt;&amp;M3Section&gt;</code>
- [L147](../../../native/hots-render/src/m3.rs#L147) <code>pub fn M3Asset::tag_histogram(&amp;self) -&gt; BTreeMap&lt;&amp;str, usize&gt;</code> Вызовы и конструкции <code>entry, as_str, or_default</code>
- [L155](../../../native/hots-render/src/m3.rs#L155) <code>pub fn M3Asset::read_section&lt;R: Read + Seek&gt;( &amp;self, source: &amp;mut R, section_index: usize, ) -&gt; Result&lt;Vec&lt;u8&gt;, M3Error&gt;</code> Вызовы и конструкции <code>ok_or, MissingSection, try_from, map_err, Invalid, seek</code>
- [L174](../../../native/hots-render/src/m3.rs#L174) <code>fn validate_header(header: M3Header, file_len: u64) -&gt; Result&lt;(), M3Error&gt;</code> Вызовы и конструкции <code>checked_mul, ok_or_else, Invalid, checked_add</code>
- [L196](../../../native/hots-render/src/m3.rs#L196) <code>fn validate_and_measure_sections( sections: &amp;mut [M3Section], header: M3Header, file_len: u64, ) -&gt; Result&lt;(), M3Error&gt;</code> Вызовы и конструкции <code>enumerate, filter, sort_unstable, let, unwrap_or, Invalid</code>
- [L232](../../../native/hots-render/src/m3.rs#L232) <code>fn le_u32(bytes: &amp;[u8], offset: usize) -&gt; u32</code> Вызовы и конструкции <code>from_le_bytes, try_into, expect</code>
- [L236](../../../native/hots-render/src/m3.rs#L236) <code>fn decode_disk_tag(mut bytes: [u8; 4]) -&gt; String</code> Вызовы и конструкции <code>reverse, from_utf8_lossy, into_owned</code>
- [L247](../../../native/hots-render/src/m3.rs#L247) <code>fn fixture() -&gt; Cursor&lt;Vec&lt;u8&gt;&gt;</code> Вызовы и конструкции <code>copy_from_slice, to_le_bytes</code>
- [L267](../../../native/hots-render/src/m3.rs#L267) <code>fn inspects_header_without_loading_payload_sections()</code> Вызовы и конструкции <code>inspect, fixture, expect, file_len, sections, model_section</code>
- [L277](../../../native/hots-render/src/m3.rs#L277) <code>fn reads_one_section_on_demand()</code> Вызовы и конструкции <code>fixture, inspect, expect, read_section, position</code>
- [L285](../../../native/hots-render/src/m3.rs#L285) <code>fn rejects_invalid_model_reference()</code> Вызовы и конструкции <code>fixture, get_mut, copy_from_slice, to_le_bytes, inspect, Invalid</code>
- [L295](../../../native/hots-render/src/m3.rs#L295) <code>fn reads_sequential_asset_payload()</code> Вызовы и конструкции <code>fixture, into_inner, read, as_slice, sections, model_section</code>
- [L303](../../../native/hots-render/src/m3.rs#L303) <code>fn accepts_zero_offset_empty_sections()</code> Вызовы и конструкции <code>fixture, get_mut, copy_from_slice, to_le_bytes, inspect, expect</code>
