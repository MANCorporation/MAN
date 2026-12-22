// MAN's liquid glass for a rounded shape on the desktop: the wallpaper behind it through
// MAN Blur's own glass pipeline (the one the MAN Bar, the menus and the launcher use:
// frost, light bent and split at the edge, a rim lit from the upper left).
//
// Only the wallpaper can be behind the sidebar and the widgets, so it is a picture of the
// wallpaper, drawn again when something changes, not a live view of the screen.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Background from 'resource:///org/gnome/shell/ui/background.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

// The same mask as the launcher's (man-bar/launcher.js).
const MASK_DECLARATIONS = `
uniform float width;
uniform float height;
uniform float radius;
`;
const MASK_CODE = `
vec2 man_size = vec2(width, height);
vec2 man_half = man_size * 0.5;
vec2 man_q = abs(cogl_tex_coord_in[0].st * man_size - man_half) - man_half + vec2(radius);
float man_d = length(max(man_q, vec2(0.0))) + min(max(man_q.x, man_q.y), 0.0) - radius;
cogl_color_out *= clamp(0.5 - man_d, 0.0, 1.0);
`;

const RoundedMask = GObject.registerClass(
class RoundedMask extends Clutter.ShaderEffect {
    _init(radius) {
        super._init();
        this._radius = radius;
    }

    vfunc_get_static_snippet() {
        return Cogl.Snippet.new(Cogl.SnippetHook.FRAGMENT, MASK_DECLARATIONS, MASK_CODE);
    }

    vfunc_paint_target(node, context) {
        const actor = this.get_actor();
        this.set_uniform_float('width', 1, [actor.width]);
        this.set_uniform_float('height', 1, [actor.height]);
        this.set_uniform_float('radius', 1, [this._radius]);
        super.vfunc_paint_target(node, context);
    }
});

let pipelineClass = null;

/// MAN Blur's Pipeline class; null while MAN Blur is off.
async function loadPipeline() {
    const blur = global.man_blur;
    if (!blur?._effects_manager || !blur?._pipelines_manager)
        return null;
    const dir = blur.path ?? '/usr/share/gnome-shell/extensions/man-blur@man.invalid';
    pipelineClass ??= (await import(`file://${dir}/pipelines/pipeline.js`)).Pipeline;
    return pipelineClass;
}

export class Glass {
    /// `parent`: the actor it is drawn in, under everything else there.
    constructor(parent) {
        const scale = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        this._scale = scale;
        this.actor = new Clutter.Actor({clip_to_allocation: true, reactive: false,
            layout_manager: new Clutter.FixedLayout()});
        // Destroyed with its parent (a window that closes): the pipeline lets go by itself then.
        this.actor.connect('destroy', () => {
            this.actor = null;
            this._letGo();
            this._dropBackground();
        });
        this._mask = new RoundedMask(0);
        this.actor.add_effect(this._mask);
        this._picture = new St.Widget({layout_manager: new Clutter.FixedLayout()});
        this.actor.add_child(this._picture);
        parent.insert_child_at_index(this.actor, 0);
        this._shine(scale);
    }

    async _shine(scale) {
        try {
            const Pipeline = await loadPipeline();
            if (!this.actor)
                return;
            if (!Pipeline)
                throw new Error('MAN Blur is off');
            const blur = global.man_blur;
            this._pipeline = new Pipeline(blur._effects_manager, blur._pipelines_manager, 'pipeline_man_glass', this.actor);
            this._setRadius();
        } catch (e) {
            console.warn(`MAN Widgets: plain blur (${e.message})`);
            this.actor?.add_effect(new Shell.BlurEffect({radius: 40 * scale, brightness: 0.9, mode: Shell.BlurMode.ACTOR}));
        }
    }

    _setRadius() {
        for (const effect of this._pipeline?.effects ?? []) {
            if ('corner_radius' in effect)
                effect.corner_radius = this._radius / this._scale;
        }
    }

    /// Where it is: in its parent (x, y) and on the screen (screenX, screenY), in pixels.
    place({x, y, width, height, radius, screenX, screenY, monitor}) {
        if (!this.actor)
            return;
        if (monitor !== this._monitor) {
            const m = Main.layoutManager.monitors[monitor];
            if (!m)
                return;
            this._monitor = monitor;
            this._dropBackground();
            this._picture.set_size(m.width, m.height);
            this._background = new Background.BackgroundManager({container: this._picture,
                monitorIndex: monitor, controlPosition: false});
        }
        const m = Main.layoutManager.monitors[monitor];
        this.actor.set_position(x, y);
        this.actor.set_size(width, height);
        this._picture.set_position(m.x - screenX, m.y - screenY);
        if (radius !== this._radius) {
            this._radius = radius;
            this._mask._radius = radius;
            this._mask.queue_repaint();
            this._setRadius();
        }
    }

    /// The screens changed: the wallpaper has to be made again.
    forget() {
        this._monitor = undefined;
    }

    /// MAN Blur may have been turned off before (glass off, logging out): its side of these
    /// connections is gone then, and it says so.
    _letGo() {
        const pipeline = this._pipeline;
        this._pipeline = null;
        try {
            pipeline?.remove_connections();
        } catch {
        }
    }

    _dropBackground() {
        const background = this._background;
        this._background = null;
        background?.destroy();
    }

    destroy() {
        // Before the actor: afterwards there is nothing left to take the effects from.
        try {
            this._pipeline?.remove_pipeline_from_actor();
        } catch {
        }
        this.actor?.destroy();
    }
}
