use super::branding_writer::write_branding;
use super::options_writer::force_resource_packs;
use super::shader_policy::ShaderPolicy;
use crate::shared::client_options::ClientOptions;
use crate::shared::feedback::Feedback;
use crate::shared::files::FileError;
use crate::shared::game_instance::GameInstance;

pub(super) fn apply_pack_client_settings(
    instance: &GameInstance,
    minecraft_version: &str,
    options: Option<&ClientOptions>,
    shaders: &ShaderPolicy<'_>,
    feedback: Feedback<'_>,
) {
    let apply = || -> Result<(), FileError> {
        if let Some(options) = options {
            force_resource_packs(instance, &options.resource_packs)?;
            if shaders.apply_choice(options)? && shaders.bumped() {
                feedback.status(format!(
                    "Shader du pack appliqué : {}.",
                    options.shader_pack
                ));
            }
        }
        write_branding(
            instance,
            minecraft_version,
            options.map(|options| options.resource_packs.as_slice()),
        )
    };
    if let Err(cause) = apply() {
        feedback.status(format!("Réglages du pack non appliqués : {cause}"));
    }
}
