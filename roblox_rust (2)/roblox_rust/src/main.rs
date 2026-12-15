#![windows_subsystem = "windows"]

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;

// ---------- Estados e recursos ----------

#[derive(States, Default, Debug, Clone, Eq, PartialEq, Hash)]
enum Fase {
    #[default]
    Jogando, // o app ja abre direto no jogo
    Menu,
}

#[derive(Resource)]
struct Orbit {
    yaw: f32,
    pitch: f32,
    dist: f32,
}

#[derive(Resource)]
struct Colliders(Vec<(Vec2, Vec2)>); // (centro xz, metade do tamanho xz)

#[derive(Resource, Default)]
struct Chat {
    open: bool,
    input: String,
    msgs: Vec<String>,
}

// ---------- Componentes ----------

#[derive(Component)]
struct Player {
    vel_y: f32,
    speed: f32,
    moving: bool,
}

#[derive(Component)]
struct Limb {
    phase: f32,
}

#[derive(Component)]
struct CursorNode;
#[derive(Component)]
struct ChatLog;
#[derive(Component)]
struct ChatInput;
#[derive(Component)]
struct MenuRoot;
#[derive(Component)]
enum MenuBtn {
    Continuar,
    Sair,
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Roblox em Rust".into(),
                        ..default()
                    }),
                    ..default()
                })
                .set(ImagePlugin::default_nearest()),
        )
        .insert_resource(ClearColor(Color::srgb(0.53, 0.81, 0.92)))
        .insert_resource(AmbientLight {
            color: Color::WHITE,
            brightness: 400.0,
        })
        .insert_resource(Orbit {
            yaw: 0.0,
            pitch: -0.4,
            dist: 12.0,
        })
        .insert_resource(Chat::default())
        .init_state::<Fase>()
        .add_systems(Startup, (setup_world, setup_ui, setup_cursor))
        .add_systems(OnEnter(Fase::Menu), spawn_menu)
        .add_systems(OnExit(Fase::Menu), despawn_menu)
        .add_systems(
            Update,
            (
                escape,
                chat_keys.run_if(in_state(Fase::Jogando)),
                chat_ui,
                orbit_input.run_if(in_state(Fase::Jogando)),
                move_player.run_if(in_state(Fase::Jogando)),
                animate_limbs.run_if(in_state(Fase::Jogando)),
                camera_follow,
                cursor_follow,
                menu_buttons.run_if(in_state(Fase::Menu)),
            ),
        )
        .run();
}

// ---------- Mundo e personagem ----------

fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn(Camera3dBundle::default());

    commands.spawn(DirectionalLightBundle {
        directional_light: DirectionalLight {
            shadows_enabled: true,
            ..default()
        },
        transform: Transform::from_xyz(20.0, 40.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        ..default()
    });

    // Chao
    commands.spawn(PbrBundle {
        mesh: meshes.add(Cuboid::new(200.0, 0.2, 200.0)),
        material: materials.add(Color::srgb(0.35, 0.65, 0.3)),
        transform: Transform::from_xyz(0.0, -0.1, 0.0),
        ..default()
    });

    // Mapa: lanchonete de hamburguer
    let mut colliders: Vec<(Vec2, Vec2)> = Vec::new();
    construir_lanchonete(&mut commands, &mut meshes, &mut materials, &mut colliders);
    commands.insert_resource(Colliders(colliders));

    // Personagem noob
    let amarelo = materials.add(Color::srgb(0.96, 0.8, 0.19));
    let azul = materials.add(Color::srgb(0.05, 0.41, 0.67));
    let verde = materials.add(Color::srgb(0.3, 0.6, 0.3));
    let preto = materials.add(Color::srgb(0.05, 0.05, 0.05));
    let membro = meshes.add(Cuboid::new(0.5, 1.0, 0.5));

    commands
        .spawn((
            SpatialBundle::from_transform(Transform::from_xyz(0.0, 0.0, 0.0)),
            Player {
                vel_y: 0.0,
                speed: 8.0,
                moving: false,
            },
        ))
        .with_children(|c| {
            // torso
            c.spawn(PbrBundle {
                mesh: meshes.add(Cuboid::new(1.0, 1.0, 0.5)),
                material: azul.clone(),
                transform: Transform::from_xyz(0.0, 1.5, 0.0),
                ..default()
            });
            // cabeca
            c.spawn(PbrBundle {
                mesh: meshes.add(Cuboid::new(0.8, 0.8, 0.8)),
                material: amarelo.clone(),
                transform: Transform::from_xyz(0.0, 2.4, 0.0),
                ..default()
            });
            // olhos
            for x in [-0.18, 0.18] {
                c.spawn(PbrBundle {
                    mesh: meshes.add(Cuboid::new(0.1, 0.1, 0.05)),
                    material: preto.clone(),
                    transform: Transform::from_xyz(x, 2.5, -0.41),
                    ..default()
                });
            }
            // pernas e bracos (pivo no quadril / ombro, para balancar)
            let partes = [
                (0.25, 1.0, 1.0, verde.clone()),
                (-0.25, 1.0, -1.0, verde.clone()),
                (0.75, 2.0, -1.0, amarelo.clone()),
                (-0.75, 2.0, 1.0, amarelo.clone()),
            ];
            for (x, y, fase, mat) in partes {
                c.spawn((
                    SpatialBundle::from_transform(Transform::from_xyz(x, y, 0.0)),
                    Limb { phase: fase },
                ))
                .with_children(|p| {
                    p.spawn(PbrBundle {
                        mesh: membro.clone(),
                        material: mat,
                        transform: Transform::from_xyz(0.0, -0.5, 0.0),
                        ..default()
                    });
                });
            }
        });
}

// ---------- Interface (chat) ----------

fn setup_ui(mut commands: Commands) {
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: 20.0,
                color: Color::WHITE,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(10.0),
            ..default()
        }),
        ChatLog,
    ));
    commands.spawn((
        TextBundle::from_section(
            "",
            TextStyle {
                font_size: 22.0,
                color: Color::srgb(1.0, 1.0, 0.4),
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(210.0),
            ..default()
        }),
        ChatInput,
    ));
    commands.spawn(
        TextBundle::from_section(
            "WASD: andar | Espaco: pular | Botao direito: camera | Scroll: zoom | Enter: chat | Esc: menu",
            TextStyle {
                font_size: 16.0,
                color: Color::WHITE,
                ..default()
            },
        )
        .with_style(Style {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            bottom: Val::Px(10.0),
            ..default()
        }),
    );
}

fn chat_ui(
    chat: Res<Chat>,
    mut log: Query<&mut Text, (With<ChatLog>, Without<ChatInput>)>,
    mut inp: Query<&mut Text, With<ChatInput>>,
) {
    if !chat.is_changed() {
        return;
    }
    let inicio = chat.msgs.len().saturating_sub(8);
    log.single_mut().sections[0].value = chat.msgs[inicio..].join("\n");
    inp.single_mut().sections[0].value = if chat.open {
        format!("> {}_", chat.input)
    } else {
        String::new()
    };
}

fn chat_keys(
    mut ev: EventReader<KeyboardInput>,
    mut chat: ResMut<Chat>,
    mut players: Query<&mut Player>,
) {
    for e in ev.read() {
        if e.state != ButtonState::Pressed {
            continue;
        }
        if !chat.open {
            if e.logical_key == Key::Enter {
                chat.open = true;
                chat.input.clear();
            }
            continue;
        }
        match &e.logical_key {
            Key::Enter => {
                let txt = chat.input.trim().to_string();
                chat.open = false;
                chat.input.clear();
                if txt.is_empty() {
                    continue;
                }
                if let Some(cmd) = txt.strip_prefix('/') {
                    let partes: Vec<&str> = cmd.split_whitespace().collect();
                    match partes.as_slice() {
                        ["velocidade", n] => {
                            if let Ok(v) = n.parse::<f32>() {
                                for mut p in &mut players {
                                    p.speed = v.clamp(1.0, 100.0);
                                }
                                chat.msgs.push(format!("[Admin] velocidade = {v}"));
                            }
                        }
                        ["limpar"] => chat.msgs.clear(),
                        _ => chat
                            .msgs
                            .push("[Admin] comandos: /velocidade N, /limpar".to_string()),
                    }
                } else {
                    chat.msgs.push(format!("Noob: {txt}"));
                }
            }
            Key::Backspace => {
                chat.input.pop();
            }
            Key::Space => chat.input.push(' '),
            Key::Character(s) => {
                if chat.input.len() < 120 {
                    chat.input.push_str(s.as_str());
                }
            }
            _ => {}
        }
    }
}

// ---------- Controles, camera e animacao ----------

fn orbit_input(
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut orbit: ResMut<Orbit>,
) {
    for m in motion.read() {
        if buttons.pressed(MouseButton::Right) {
            orbit.yaw -= m.delta.x * 0.005;
            orbit.pitch = (orbit.pitch - m.delta.y * 0.005).clamp(-1.4, 0.3);
        }
    }
    for w in wheel.read() {
        orbit.dist = (orbit.dist - w.y).clamp(3.0, 40.0);
    }
}

fn move_player(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    orbit: Res<Orbit>,
    chat: Res<Chat>,
    cols: Res<Colliders>,
    mut q: Query<(&mut Transform, &mut Player)>,
) {
    let (mut t, mut p) = q.single_mut();
    let dt = time.delta_seconds();
    let mut dir = Vec3::ZERO;

    if !chat.open {
        let giro = Quat::from_rotation_y(orbit.yaw);
        let frente = giro * Vec3::NEG_Z;
        let direita = giro * Vec3::X;
        if keys.pressed(KeyCode::KeyW) {
            dir += frente;
        }
        if keys.pressed(KeyCode::KeyS) {
            dir -= frente;
        }
        if keys.pressed(KeyCode::KeyD) {
            dir += direita;
        }
        if keys.pressed(KeyCode::KeyA) {
            dir -= direita;
        }
        if keys.just_pressed(KeyCode::Space) && t.translation.y <= 0.001 {
            p.vel_y = 9.0;
        }
    }

    p.moving = dir.length_squared() > 0.0;
    if p.moving {
        let d = dir.normalize();
        t.translation += d * p.speed * dt;
        let alvo = Quat::from_rotation_y(f32::atan2(-d.x, -d.z));
        t.rotation = t.rotation.slerp(alvo, (10.0 * dt).min(1.0));
    }

    // colisao simples com paredes e moveis
    if t.translation.y < 1.5 {
        for (c, h) in cols.0.iter() {
            let dx = t.translation.x - c.x;
            let dz = t.translation.z - c.y;
            let ox = h.x + 0.5 - dx.abs();
            let oz = h.y + 0.5 - dz.abs();
            if ox > 0.0 && oz > 0.0 {
                if ox < oz {
                    t.translation.x += ox * dx.signum();
                } else {
                    t.translation.z += oz * dz.signum();
                }
            }
        }
    }

    p.vel_y -= 25.0 * dt;
    t.translation.y += p.vel_y * dt;
    if t.translation.y < 0.0 {
        t.translation.y = 0.0;
        p.vel_y = 0.0;
    }
}

fn animate_limbs(
    time: Res<Time>,
    players: Query<&Player>,
    mut limbs: Query<(&mut Transform, &Limb)>,
) {
    let p = players.single();
    let t = time.elapsed_seconds();
    for (mut tr, l) in &mut limbs {
        let alvo = if p.moving {
            (t * 10.0).sin() * 0.9 * l.phase
        } else {
            0.0
        };
        tr.rotation = tr.rotation.slerp(Quat::from_rotation_x(alvo), 0.3);
    }
}

fn camera_follow(
    orbit: Res<Orbit>,
    players: Query<&Transform, (With<Player>, Without<Camera3d>)>,
    mut cams: Query<&mut Transform, (With<Camera3d>, Without<Player>)>,
) {
    let alvo = players.single().translation + Vec3::new(0.0, 2.0, 0.0);
    let mut cam = cams.single_mut();
    let giro = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
    cam.translation = alvo + giro * Vec3::Z * orbit.dist;
    cam.look_at(alvo, Vec3::Y);
}

// ---------- Menu ----------

fn escape(
    keys: Res<ButtonInput<KeyCode>>,
    mut chat: ResMut<Chat>,
    state: Res<State<Fase>>,
    mut next: ResMut<NextState<Fase>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        if chat.open {
            chat.open = false;
            chat.input.clear();
        } else {
            next.set(match state.get() {
                Fase::Jogando => Fase::Menu,
                Fase::Menu => Fase::Jogando,
            });
        }
    }
}

fn spawn_menu(mut commands: Commands) {
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(16.0),
                    ..default()
                },
                background_color: Color::srgba(0.0, 0.0, 0.0, 0.6).into(),
                ..default()
            },
            MenuRoot,
        ))
        .with_children(|p| {
            p.spawn(TextBundle::from_section(
                "Roblox em Rust",
                TextStyle {
                    font_size: 56.0,
                    color: Color::WHITE,
                    ..default()
                },
            ));
            for (nome, tipo) in [("Continuar", MenuBtn::Continuar), ("Sair", MenuBtn::Sair)] {
                p.spawn((
                    ButtonBundle {
                        style: Style {
                            width: Val::Px(220.0),
                            height: Val::Px(56.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        background_color: Color::srgb(0.2, 0.45, 0.9).into(),
                        ..default()
                    },
                    tipo,
                ))
                .with_children(|b| {
                    b.spawn(TextBundle::from_section(
                        nome,
                        TextStyle {
                            font_size: 28.0,
                            color: Color::WHITE,
                            ..default()
                        },
                    ));
                });
            }
        });
}

fn despawn_menu(mut commands: Commands, q: Query<Entity, With<MenuRoot>>) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
}

fn menu_buttons(
    q: Query<(&Interaction, &MenuBtn), Changed<Interaction>>,
    mut next: ResMut<NextState<Fase>>,
    mut exit: EventWriter<AppExit>,
) {
    for (i, b) in &q {
        if *i == Interaction::Pressed {
            match b {
                MenuBtn::Continuar => next.set(Fase::Jogando),
                MenuBtn::Sair => {
                    exit.send(AppExit::Success);
                }
            }
        }
    }
}

// ---------- Cursor estilo Roblox antigo (seta desenhada em pixels) ----------

fn setup_cursor(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if let Ok(mut w) = windows.get_single_mut() {
        w.cursor.visible = false; // esconde o cursor do Windows
    }

    const SETA: &[&str] = &[
        "#",
        "##",
        "#.#",
        "#..#",
        "#...#",
        "#....#",
        "#.....#",
        "#......#",
        "#.......#",
        "#........#",
        "#.....#####",
        "#..#..#",
        "#.# #..#",
        "##  #..#",
        "#    #..#",
        "     #..#",
        "      ##",
    ];
    let largura = 12u32;
    let altura = SETA.len() as u32;
    let mut dados: Vec<u8> = Vec::new();
    for linha in SETA {
        let mut chars: Vec<char> = linha.chars().collect();
        chars.resize(largura as usize, ' ');
        for c in chars {
            match c {
                '#' => dados.extend([0u8, 0, 0, 255]),
                '.' => dados.extend([255u8, 255, 255, 255]),
                _ => dados.extend([0u8, 0, 0, 0]),
            }
        }
    }
    let imagem = Image::new(
        Extent3d {
            width: largura,
            height: altura,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        dados,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let handle = images.add(imagem);

    commands.spawn((
        ImageBundle {
            image: UiImage::new(handle),
            style: Style {
                position_type: PositionType::Absolute,
                width: Val::Px(largura as f32 * 2.0),
                height: Val::Px(altura as f32 * 2.0),
                ..default()
            },
            z_index: ZIndex::Global(100),
            ..default()
        },
        CursorNode,
    ));
}

fn cursor_follow(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut q: Query<(&mut Style, &mut Visibility), With<CursorNode>>,
) {
    let Ok(w) = windows.get_single() else { return };
    let Ok((mut estilo, mut vis)) = q.get_single_mut() else { return };
    if let Some(p) = w.cursor_position() {
        estilo.left = Val::Px(p.x);
        estilo.top = Val::Px(p.y);
        *vis = Visibility::Inherited;
    } else {
        *vis = Visibility::Hidden;
    }
}

// ---------- Mapa: lanchonete (desenho original, estilo hamburgueria) ----------

fn caixa(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    cols: &mut Vec<(Vec2, Vec2)>,
    centro: Vec3,
    tam: Vec3,
    cor: Color,
    solido: bool,
) {
    commands.spawn(PbrBundle {
        mesh: meshes.add(Cuboid::new(tam.x, tam.y, tam.z)),
        material: materials.add(cor),
        transform: Transform::from_translation(centro),
        ..default()
    });
    if solido {
        cols.push((Vec2::new(centro.x, centro.z), Vec2::new(tam.x / 2.0, tam.z / 2.0)));
    }
}

fn construir_lanchonete(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    cols: &mut Vec<(Vec2, Vec2)>,
) {
    macro_rules! c {
        ($centro:expr, $tam:expr, $cor:expr, $solido:expr) => {
            caixa(commands, meshes, materials, cols, $centro, $tam, $cor, $solido)
        };
    }
    let parede = Color::srgb(0.95, 0.9, 0.8);
    let vermelho = Color::srgb(0.8, 0.12, 0.1);
    let cinza = Color::srgb(0.75, 0.75, 0.78);
    let escuro = Color::srgb(0.15, 0.15, 0.17);

    // calcada ate a porta e piso interno
    c!(Vec3::new(0.0, 0.02, -5.0), Vec3::new(6.0, 0.04, 10.0), Color::srgb(0.6, 0.6, 0.62), false);
    c!(Vec3::new(0.0, 0.02, -18.0), Vec3::new(24.0, 0.04, 16.0), Color::srgb(0.92, 0.85, 0.7), false);

    // paredes (porta no meio da frente, 4 de largura)
    c!(Vec3::new(0.0, 2.5, -26.0), Vec3::new(24.0, 5.0, 0.5), parede, true);
    c!(Vec3::new(-12.0, 2.5, -18.0), Vec3::new(0.5, 5.0, 16.0), parede, true);
    c!(Vec3::new(12.0, 2.5, -18.0), Vec3::new(0.5, 5.0, 16.0), parede, true);
    c!(Vec3::new(-7.0, 2.5, -10.0), Vec3::new(10.0, 5.0, 0.5), parede, true);
    c!(Vec3::new(7.0, 2.5, -10.0), Vec3::new(10.0, 5.0, 0.5), parede, true);
    c!(Vec3::new(0.0, 4.25, -10.0), Vec3::new(4.0, 1.5, 0.5), vermelho, false);
    // faixa vermelha na frente
    c!(Vec3::new(0.0, 4.6, -9.7), Vec3::new(24.0, 0.8, 0.1), vermelho, false);

    // balcao
    c!(Vec3::new(-2.0, 0.6, -20.0), Vec3::new(14.0, 1.2, 1.5), Color::srgb(0.9, 0.35, 0.1), true);
    c!(Vec3::new(-2.0, 1.28, -20.0), Vec3::new(14.4, 0.16, 1.9), cinza, false);

    // cozinha: chapas, geladeira e bancada
    for x in [-6.0, -2.0, 2.0] {
        c!(Vec3::new(x, 0.6, -24.0), Vec3::new(2.5, 1.2, 1.5), escuro, true);
        c!(Vec3::new(x, 1.23, -24.0), Vec3::new(2.3, 0.06, 1.3), Color::srgb(0.9, 0.3, 0.1), false);
    }
    c!(Vec3::new(9.0, 1.5, -24.0), Vec3::new(2.0, 3.0, 1.5), cinza, true);
    c!(Vec3::new(-9.5, 0.55, -24.0), Vec3::new(3.0, 1.1, 1.2), cinza, true);

    // mesas e bancos dos clientes
    for x in [-8.0, -4.5, 5.0, 8.5] {
        c!(Vec3::new(x, 0.5, -14.0), Vec3::new(0.3, 1.0, 0.3), escuro, false);
        c!(Vec3::new(x, 1.0, -14.0), Vec3::new(2.2, 0.15, 1.4), Color::srgb(0.6, 0.4, 0.2), true);
        c!(Vec3::new(x, 0.3, -15.3), Vec3::new(0.6, 0.6, 0.6), vermelho, false);
        c!(Vec3::new(x, 0.3, -12.7), Vec3::new(0.6, 0.6, 0.6), vermelho, false);
    }

    // placa gigante de hamburguer na frente
    c!(Vec3::new(10.0, 3.0, -6.0), Vec3::new(0.4, 6.0, 0.4), escuro, true);
    let camadas = [
        (0.7, 3.0, Color::srgb(0.85, 0.6, 0.25)),  // pao de baixo
        (0.5, 3.3, Color::srgb(0.4, 0.2, 0.1)),    // carne
        (0.2, 3.5, Color::srgb(0.98, 0.8, 0.15)),  // queijo
        (0.25, 3.4, Color::srgb(0.3, 0.7, 0.2)),   // alface
        (0.3, 3.2, Color::srgb(0.85, 0.15, 0.1)),  // tomate
        (1.0, 3.0, Color::srgb(0.9, 0.65, 0.3)),   // pao de cima
    ];
    let mut y = 6.0;
    for (altura, largura, cor) in camadas {
        c!(Vec3::new(10.0, y + altura / 2.0, -6.0), Vec3::new(largura, altura, largura), cor, false);
        y += altura;
    }
}
