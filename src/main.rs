use chrono::{DateTime, Local, Timelike, Utc};
use leptos::prelude::*;
use leptos_use::use_timestamp;
use std::rc::Rc;
use web_sys::{AudioContext, GainNode, OscillatorNode, OscillatorType, SpeechSynthesisUtterance};

fn main() {
    leptos::mount::mount_to_body(App);
}

fn load_setting_f32(key: &str, default: f32) -> f32 {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .and_then(|ls| ls.get_item(key).ok().flatten())
        .and_then(|val| val.parse().ok())
        .unwrap_or(default)
}

fn save_setting(key: &str, value: &str) {
    if let Some(ls) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = ls.set_item(key, value);
    }
}

#[component]
fn App() -> impl IntoView {
    let audio_context = Rc::new(AudioContext::new().unwrap());
    let timestamp = use_timestamp();

    let sound_enabled = RwSignal::new(false);
    let speech_enabled = RwSignal::new(false);

    let min_freq = RwSignal::new(load_setting_f32("audimer_min_freq", 220.0));
    let max_freq = RwSignal::new(load_setting_f32("audimer_max_freq", 660.0));

    Effect::new(move |_| {
        save_setting("audimer_min_freq", &min_freq.get().to_string());
        save_setting("audimer_max_freq", &max_freq.get().to_string());
    });

    let audio_nodes = StoredValue::<Option<(OscillatorNode, GainNode)>>::new(None);
    let last_announced_minute = RwSignal::new(-1);

    let formatted_time = move || {
        DateTime::from_timestamp_millis(timestamp.get() as i64)
            .map(|dt| dt.with_timezone(&Local).format("%H:%M").to_string())
            .unwrap_or_default()
    };

    let audio_context_effect = audio_context.clone();

    Effect::new(move |_| {
        let now =
            DateTime::<Utc>::from_timestamp_millis(timestamp.get() as i64).unwrap_or_default();
        let minute = now.minute() as i64;
        let second = now.second() as f32;

        if speech_enabled.get() && minute % 5 == 0 && minute != last_announced_minute.get() {
            speak_text(&formatted_time());
            last_announced_minute.set(minute);
        }

        if let Some((osc, _gain)) = audio_nodes.get_value() {
            if sound_enabled.get() {
                let progress = ((minute % 5) as f32 * 60.0 + second) / 300.0;
                let min = min_freq.get();
                let max = max_freq.get();
                let frequency = min + (progress * (max - min));

                let ctx_now = audio_context_effect.current_time();
                let _ = osc
                    .frequency()
                    .linear_ramp_to_value_at_time(frequency, ctx_now + 0.1);
            }
        }
    });

    view! {
        <div id="content">
            <h1>"Audimer"</h1>
            <p id="description">"Audio-Timer für ein besseres Zeitgefühl"</p>

            <div id="time-display">
                <p id="time">{move || formatted_time()}</p>
            </div>

            <div class="controls">
                <button
                    class:active=move || sound_enabled.get()
                    on:click=move |_| {
                        let _ = audio_context.resume();
                        sound_enabled.update(|v| *v = !*v);

                        if sound_enabled.get() && audio_nodes.get_value().is_none() {
                            let osc = audio_context.create_oscillator().unwrap();
                            let gain = audio_context.create_gain().unwrap();
                            osc.set_type(OscillatorType::Sine);
                            osc.frequency().set_value(min_freq.get());

                            gain.gain().set_value(0.0);
                            let ctx_now = audio_context.current_time();
                            let _ = gain.gain().set_target_at_time(0.05, ctx_now, 0.05);

                            osc.connect_with_audio_node(&gain).unwrap();
                            gain.connect_with_audio_node(&audio_context.destination()).unwrap();

                            osc.start().unwrap();
                            audio_nodes.set_value(Some((osc, gain)));
                        } else if let Some((_osc, gain)) = audio_nodes.get_value() {
                            let target_volume = if sound_enabled.get() { 0.05 } else { 0.0 };
                            let ctx_now = audio_context.current_time();
                            let _ = gain.gain().set_target_at_time(target_volume, ctx_now, 0.05);
                        }
                    }
                >
                    {move || if sound_enabled.get() { "Ton: AN" } else { "Ton: AUS" }}
                </button>

                <button
                    class:active=move || speech_enabled.get()
                    on:click=move |_| {
                        let newly_enabled = !speech_enabled.get();
                        speech_enabled.set(newly_enabled);

                        if newly_enabled {
                            let now = DateTime::<Utc>::from_timestamp_millis(timestamp.get() as i64)
                                .unwrap_or_default();

                            speak_text(&formatted_time());
                            last_announced_minute.set(now.minute() as i64);
                        } else {
                            let window = web_sys::window().expect("no window");
                            if let Ok(synth) = window.speech_synthesis() {
                                synth.cancel();
                            }
                        }
                    }
                >
                    {move || if speech_enabled.get() { "Sprache: AN" } else { "Sprache: AUS" }}
                </button>
            </div>

            <div class="settings">
                <div class="setting-group">
                    <label>"Start-Frequenz (Hz):"</label>
                    <input
                        type="number"
                        prop:value=move || min_freq.get()
                        on:input=move |ev| {
                            if let Ok(val) = event_target_value(&ev).parse::<f32>() {
                                min_freq.set(val);
                            }
                        }
                    />
                </div>
                <div class="setting-group">
                    <label>"Ziel-Frequenz (Hz):"</label>
                    <input
                        type="number"
                        prop:value=move || max_freq.get()
                        on:input=move |ev| {
                            if let Ok(val) = event_target_value(&ev).parse::<f32>() {
                                max_freq.set(val);
                            }
                        }
                    />
                </div>
                <button
                    class="reset-btn"
                    on:click=move |_| {
                        min_freq.set(220.0);
                        max_freq.set(660.0);
                    }
                >
                    "Standard wiederherstellen"
                </button>
            </div>
        </div>
    }
}

fn speak_text(text: &str) {
    let window = web_sys::window().expect("no window");
    if let Ok(synth) = window.speech_synthesis() {
        synth.cancel();
        let utterance = SpeechSynthesisUtterance::new_with_text(text).unwrap();
        utterance.set_lang("de-DE");
        let _ = synth.speak(&utterance);
    }
}
