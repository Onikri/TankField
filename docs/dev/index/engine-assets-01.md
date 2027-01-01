# Ресурсы движка

[Все разделы](README.md)

## [native/engine-assets/Cargo.toml](../../../native/engine-assets/Cargo.toml)

Состав пакета, зависимости и параметры Cargo


## [native/engine-assets/src/lib.rs](../../../native/engine-assets/src/lib.rs)

Ресурсы движка

Типы и модули <code>Handle, MeshVertex, MeshAsset, Submesh, Bone, SkeletonAsset, AnimationTargetId, AnimationClip, AnimationTrack, AnimatedProperty, TextureSemantic, TextureSlot, MaterialAsset, ParticleEmitterAsset, RibbonEmitterAsset, LightAsset, EffectAsset, AttachmentPointAsset, ModelAsset, TerrainAsset, MapActorKind, MapActorInstance, WaterSurface, MapAsset, Residency, AssetStore</code>

- [L55](../../../native/engine-assets/src/lib.rs#L55) <code>fn Handle&lt;T&gt;::clone(&amp;self) -&gt; Self</code>
- [L61](../../../native/engine-assets/src/lib.rs#L61) <code>fn Handle&lt;T&gt;::eq(&amp;self, other: &amp;Self) -&gt; bool</code>
- [L69](../../../native/engine-assets/src/lib.rs#L69) <code>fn Handle&lt;T&gt;::hash&lt;H: Hasher&gt;(&amp;self, state: &amp;mut H)</code> Вызовы и конструкции <code>hash</code>
- [L76](../../../native/engine-assets/src/lib.rs#L76) <code>pub const fn Handle&lt;T&gt;::new(index: u32, generation: u32) -&gt; Self</code>
- [L438](../../../native/engine-assets/src/lib.rs#L438) <code>fn AssetStore&lt;T&gt;::default() -&gt; Self</code>
- [L447](../../../native/engine-assets/src/lib.rs#L447) <code>pub fn AssetStore&lt;T&gt;::insert(&amp;mut self, asset: T) -&gt; Handle&lt;T&gt;</code>
- [L454](../../../native/engine-assets/src/lib.rs#L454) <code>pub fn AssetStore&lt;T&gt;::get(&amp;self, handle: &amp;Handle&lt;T&gt;) -&gt; Option&lt;Arc&lt;T&gt;&gt;</code> Вызовы и конструкции <code>then, cloned, flatten</code>
