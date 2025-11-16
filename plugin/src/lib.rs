use qemu_plugin::{
    HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register,
};

struct QemuPlugin;

impl Register for QemuPlugin {}
impl HasCallbacks for QemuPlugin {
    fn on_translation_block_translate(
        &mut self,
        _id: PluginId,
        tb: TranslationBlock,
    ) -> QemuResult<()> {
        println!(
            "{}",
            tb.instructions().count()
        );
        Ok(())
    }
}

register!(QemuPlugin);
