# Catálogo: cada clase de Unity y Godot, y su biblioteca

Dónde está en Vampire lo que hace cada clase pública de los dos motores. Es la versión larga de [De Unity y Godot a Vampire](motores.md).

| | Unity | Godot |
|---|---|---|
| Tienen una biblioteca o son parte del lenguaje | 631 | 513 |
| Faltan | 146 | 127 |
| Le tocan a `noir`, el motor | 62 | 19 |
| Son piezas internas o del editor de cada motor | 990 | 378 |

De lo que sirve para programar un juego, tiene un lugar en Vampire el 81 % de las clases de Unity y el 80 % de las de Godot. Es una cuenta por clase, no por función.

Cómo leerlo:

- **No es una copia.** Vampire hace lo mismo con menos nombres. Muchas clases de allá son aquí un campo, un caso de un `enum` o una función: `BoxCollider2D` es `physics2d.box(...)`.
- **Tener un lugar no quiere decir ser idéntica.** La biblioteca resuelve el uso común de esa clase; algunas de sus opciones menos usadas pueden no estar.
- Las listas salen del código oficial de cada motor, sin las clases del editor, los `enum` ni lo que ya no se recomienda. El reparto se hizo por nombre, y puede tener algún error.

## Ventana y dibujo

### [`window`](../lib/window.vamp)

Ventana, dibujo, teclado, ratón, pantalla táctil y lienzos.

- **Unity:** `Application`, `Display`, `DisplayInfo`, `GL`, `Graphics`, `LineRenderer`, `RefreshRate`, `RenderTexture`, `RenderTextureDescriptor`, `Resolution`, `Screen`, `SleepTimeout`, `SystemInfo`, `TrailRenderer`
- **Godot:** `Line2D`, `OS`, `Performance`, `SubViewport`, `Viewport`, `ViewportTexture`, `VisibleOnScreenEnabler2D`, `VisibleOnScreenNotifier2D`, `Window`

### [`image`](../lib/image.vamp)

Imágenes: cargar, editar puntos y guardar.

- **Unity:** `Image`, `ImageConversion`, `ScreenCapture`, `Texture`, `Texture2D`, `Texture2DArray`, `Texture3D`, `VectorImage`
- **Godot:** `BitMap`, `CanvasTexture`, `CompressedTexture2D`, `CompressedTexture2DArray`, `CompressedTexture3D`, `CompressedTextureLayered`, `DPITexture`, `DrawableTexture2D`, `GradientTexture1D`, `GradientTexture2D`, `Image`, `ImageFormatLoader`, `ImageTexture`, `ImageTexture3D`, `ImageTextureLayered`, `NoiseTexture2D`, `NoiseTexture3D`, `PortableCompressedTexture2D`, `StreamedTexture2D`, `Texture`, `Texture2D`, `Texture2DArray`, `Texture3D`, `TextureLayered`

### [`sprite`](../lib/sprite.vamp)

Láminas y animaciones por cuadros.

- **Unity:** `SecondarySpriteTexture`, `Sprite`, `SpriteAtlas`, `SpriteMask`, `SpriteParams`, `SpriteRenderer`, `SpriteShapeMetaData`, `SpriteShapeParameters`, `SpriteShapeRenderer`, `SpriteShapeSegment`, `SpriteShapeUtility`
- **Godot:** `AnimatedSprite2D`, `AnimatedTexture`, `AtlasTexture`, `Sprite2D`, `SpriteFrames`

### [`font`](../lib/font.vamp)

Letras de cualquier tipografía TTF u OTF.

- **Unity:** `Character`, `CharacterInfo`, `FaceInfo`, `FastAction`, `Font`, `FontAutoSize`, `FontDefinition`, `FontEngine`, `FontWeightPair`, `GUIText`, `GUITexture`, `Glyph`, `GlyphMetrics`, `GlyphRect`, `GlyphValueRecord`, `TextAutoSize`, `TextElement`, `TextElement.Glyph`, `TextEventManager`, `TextGenerationSettings`, `TextGenerator`, `TextSettings`, `TextShadow`, `UICharInfo`, `UILineInfo`
- **Godot:** `Font`, `FontFile`, `FontVariation`, `LabelSettings`, `SystemFont`, `TextLine`, `TextParagraph`

### [`camera`](../lib/camera.vamp)

La cámara que sigue al personaje.

- **Unity:** `Camera`, `Camera.GateFitParameters`
- **Godot:** `Camera2D`, `Parallax2D`, `ParallaxBackground`, `ParallaxLayer`

### [`lighting2d`](../lib/lighting2d.vamp)

Luces y sombras en 2D.

- **Unity:** `Light2DBase`
- **Godot:** `CanvasModulate`, `DirectionalLight2D`, `Light2D`, `LightOccluder2D`, `PointLight2D`

### [`particles`](../lib/particles.vamp)

Partículas: fuego, humo y chispas.

- **Unity:** `ParticleSystem`, `ParticleSystem.Burst`, `ParticleSystem.ColorBySpeedModule`, `ParticleSystem.ColorOverLifetimeModule`, `ParticleSystem.CustomDataModule`, `ParticleSystem.EmissionModule`, `ParticleSystem.EmitParams`, `ParticleSystem.ForceOverLifetimeModule`, `ParticleSystem.InheritVelocityModule`, `ParticleSystem.LifetimeByEmitterSpeedModule`, `ParticleSystem.LimitVelocityOverLifetimeModule`, `ParticleSystem.MainModule`, `ParticleSystem.MinMaxCurve`, `ParticleSystem.MinMaxGradient`, `ParticleSystem.NoiseModule`, `ParticleSystem.Particle`, `ParticleSystem.PlaybackState`, `ParticleSystem.RotationBySpeedModule`, `ParticleSystem.RotationOverLifetimeModule`, `ParticleSystem.ShapeModule`, `ParticleSystem.SizeBySpeedModule`, `ParticleSystem.SizeOverLifetimeModule`, `ParticleSystem.TextureSheetAnimationModule`, `ParticleSystem.TrailModule`, `ParticleSystem.Trails`, `ParticleSystem.VelocityOverLifetimeModule`, `ParticleSystemJobData`, `ParticleSystemNativeArray3`, `ParticleSystemNativeArray4`, `ParticleSystemRenderer`
- **Godot:** `CPUParticles2D`, `CPUParticles3D`, `GPUParticles2D`, `GPUParticles3D`, `ParticleProcessMaterial`

### [`color`](../lib/color.vamp)

Mezclas y degradados de color.

- **Unity:** `Color`, `Color32`, `ColorUtility`, `FillGradient`, `Gradient`, `GradientAlphaKey`, `GradientColorKey`
- **Godot:** `Color`, `ColorPalette`, `ColorRect`, `Gradient`

### [`ui`](../lib/ui.vamp)

Menús, botones y barras.

- **Unity:** `AbstractBaseField`, `AbstractGenericMenu`, `AbstractProgressBar`, `AlignmentUtils`, `Background`, `BackgroundGradient`, `BackgroundGradientStop`, `BackgroundPosition`, `BackgroundPropertyHelper`, `BackgroundRepeat`, `BackgroundRepeatInstance`, `BackgroundSize`, `BackgroundThreadAwaitable`, `BaseBoolField`, `BaseCompositeField`, `BaseField`, `BaseField.IgnoreValidationScope`, `BaseFieldMouseDragger`, `BaseListView`, `BaseListViewController`, `BaseMask64Field`, `BaseMaskField`, `BasePopupField`, `BaseSlider`, `BaseVerticalCollectionView`, `BindableElement`, `BorderParams`, `Box`, `BoxShadow`, `CallbackEventHandler`, `Canvas`, `CanvasRenderer`, `ChangeDirection`, `ChangeEvent`, `CollectionPool`, `CollectionViewController`, `CommandEventBase`, `ContextClickEvent`, `ContextualMenuManager`, `ContextualMenuManipulator`, `ContextualMenuPopulateEvent`, `CustomStyleProperty`, `CustomStyleResolvedEvent`, `CustomYieldInstruction`, `DoubleField`, `DropdownField`, `DropdownMenu`, `DropdownMenuAction`, `DropdownMenuEventInfo`, `DropdownMenuItem`, `DropdownMenuSeparator`, `EnumField`, `EventBase`, `EventCallback`, `EventCallbackDefinition`, `EventCallbackGroup`, `EventCommandNames`, `EventDispatcher`, `EventDispatcherGate`, `ExecuteCommandEvent`, `FieldMouseDragger`, `FloatField`, `Foldout`, `GUI`, `GUI.ClipScope`, `GUI.GroupScope`, `GUI.Scope`, `GUI.ScrollViewScope`, `GUIContent`, `GUIDField`, `GUIElement`, `GUILayer`, `GUILayout`, `GUILayout.AreaScope`, `GUILayout.HorizontalScope`, `GUILayout.ScrollViewScope`, `GUILayout.VerticalScope`, `GUILayoutOption`, `GUILayoutUtility`, `GUISettings`, `GUISkin`, `GUIStyle`, `GUIStyleState`, `GUIUtility`, `GenericDropdownMenu`, `GridLine`, `GridTrackSize`, `Hash128Field`, `HelpBox`, `IMGUIContainer`, `IMGUIEvent`, `IgnoreUIChangesScope`, `ImmediateModeElement`, `IntegerField`, `Label`, `Length`, `ListPool`, `ListView`, `ListViewController`, `LongField`, `Mask64Field`, `MaskField`, `MinMaxSlider`, `Painter2D`, `PickResult`, `PopupField`, `PopupWindow`, `ProgressBar`, `RadioButton`, `RadioButtonGroup`, `Range`, `RepeatButton`, `Row`, `RuntimePanelUtils`, `ScrollView`, `Scroller`, `Slider`, `SliderInt`, `Tab`, `TabView`, `TextField`, `TextInputBaseField`, `TextValueField`, `TimingData`, `Toggle`, `ToggleButtonGroup`, `ToggleButtonGroupState`, `TooltipEvent`, `TwoPaneSplitView`, `UIToolkitInputConfiguration`, `UIVertex`, `UnsignedIntegerField`, `UnsignedLongField`, `ValidateCommandEvent`, `VisualElementStyleSheetSet`
- **Godot:** `AcceptDialog`, `AspectRatioContainer`, `BaseButton`, `BoxContainer`, `Button`, `ButtonGroup`, `CenterContainer`, `CheckBox`, `CheckButton`, `ConfirmationDialog`, `Container`, `Control`, `FlowContainer`, `FoldableContainer`, `FoldableGroup`, `GridContainer`, `HBoxContainer`, `HFlowContainer`, `HScrollBar`, `HSeparator`, `HSlider`, `HSplitContainer`, `ItemList`, `Label`, `LineEdit`, `LinkButton`, `MarginContainer`, `MenuButton`, `NinePatchRect`, `OptionButton`, `Panel`, `PanelContainer`, `Popup`, `PopupMenu`, `PopupPanel`, `ProgressBar`, `Range`, `ReferenceRect`, `ScrollBar`, `ScrollContainer`, `Separator`, `Slider`, `SpinBox`, `SplitContainer`, `SubViewportContainer`, `TabBar`, `TabContainer`, `TextureButton`, `TextureProgressBar`, `TextureRect`, `VBoxContainer`, `VFlowContainer`, `VScrollBar`, `VSeparator`, `VSlider`, `VSplitContainer`

## 3D

### [`render3d`](../lib/render3d.vamp)

Dibujar en 3D: luces, sombras, materiales y niebla.

- **Unity:** `DirectionalLight`, `FrustumPlanes`, `Light`, `Material`, `MaterialDefinition`, `PointLight`, `QualitySettings`, `Renderer`, `RenderingLayerMask`, `Skybox`, `SpotLight`, `SpotLightBoxShape`, `SpotLightPyramidShape`
- **Godot:** `AnimatedSprite3D`, `BaseMaterial3D`, `Camera3D`, `DirectionalLight3D`, `Environment`, `GeometryInstance3D`, `Label3D`, `Light3D`, `Marker3D`, `Material`, `Node3D`, `ORMMaterial3D`, `OmniLight3D`, `ProceduralSkyMaterial`, `RemoteTransform3D`, `Sky`, `SpotLight3D`, `Sprite3D`, `SpriteBase3D`, `StandardMaterial3D`, `VisualInstance3D`, `WorldEnvironment`

### [`mesh`](../lib/mesh.vamp)

Figuras y terrenos en 3D.

- **Unity:** `CombineInstance`, `Mesh`, `Mesh.MeshData`, `Mesh.MeshDataArray`, `MeshFilter`, `MeshGenerationContext`, `MeshInstance`, `MeshRenderer`, `MeshWriteData`, `SubMeshDescriptor`, `SubMeshInstance`, `Terrain`, `TerrainCallbacks`, `TerrainData`, `TerrainLayer`, `TerrainMap`, `TerrainTileCoord`, `TerrainUtility`, `TextMesh`
- **Godot:** `ArrayMesh`, `BoxMesh`, `CapsuleMesh`, `Curve3D`, `CylinderMesh`, `ImmediateMesh`, `LineBase3D`, `Mesh`, `MeshDataTool`, `MeshInstance2D`, `MeshInstance3D`, `MeshTexture`, `Path3D`, `PathFollow3D`, `PlaneMesh`, `PointMesh`, `PrimitiveMesh`, `PrismMesh`, `QuadMesh`, `RibbonTrailMesh`, `SphereMesh`, `SurfaceTool`, `TextMesh`, `TorusMesh`, `Trail3D`, `TriangleMesh`, `TubeTrailMesh`

### [`model3d`](../lib/model3d.vamp)

Personajes y objetos de Blender, con animaciones.

- **Unity:** `Avatar`, `AvatarBuilder`, `AvatarMask`, `BoneWeight`, `BoneWeight1`, `HumanBone`, `HumanDescription`, `HumanLimit`, `HumanPose`, `HumanPoseHandler`, `HumanTrait`, `SkeletonBone`, `SkinnedMeshRenderer`
- **Godot:** `AimModifier3D`, `AnimationLibrary`, `BoneAttachment3D`, `BoneConstraint3D`, `BoneSpaceAdjuster3D`, `BoneTwistDisperser3D`, `ConvertTransformModifier3D`, `CopyTransformModifier3D`, `IKModifier3D`, `LimitAngularVelocityModifier3D`, `LookAtModifier3D`, `ModifierBoneTarget3D`, `PhysicalBone2D`, `PhysicalBone3D`, `PhysicalBoneSimulator3D`, `RootMotionView`, `Skeleton3D`, `SkeletonModifier3D`, `Skin`, `SkinReference`

### [`physics3d`](../lib/physics3d.vamp)

Física 3D: choques, uniones, personajes y autos.

- **Unity:** `BoxCollider`, `BoxGeometry`, `BoxcastCommand`, `CapsuleCollider`, `CapsuleGeometry`, `CapsulecastCommand`, `CharacterController`, `CharacterJoint`, `ClosestPointCommand`, `Collider`, `ColliderHit`, `Collision`, `ConfigurableJoint`, `ContactPoint`, `ConvexMeshGeometry`, `FixedJoint`, `HingeJoint`, `Joint`, `JointDrive`, `JointLimits`, `JointMotor`, `JointSpring`, `LayerMask`, `MeshCollider`, `OverlapBoxCommand`, `OverlapCapsuleCommand`, `OverlapSphereCommand`, `PhysicMaterial`, `Physics`, `PhysicsMaterial`, `PhysicsScene`, `QueryParameters`, `RaycastCommand`, `RaycastHit`, `Rigidbody`, `SphereCollider`, `SphereGeometry`, `SpherecastCommand`, `SpringJoint`, `TerrainCollider`, `TerrainGeometry`, `TriangleMeshGeometry`, `WheelCollider`, `WheelFrictionCurve`, `WheelHit`
- **Godot:** `AnimatableBody3D`, `Area3D`, `BoxShape3D`, `CapsuleShape3D`, `CharacterBody3D`, `CollisionObject3D`, `CollisionPolygon3D`, `CollisionShape3D`, `ConcavePolygonShape3D`, `ConeTwistJoint3D`, `ConvexPolygonShape3D`, `CylinderShape3D`, `Generic6DOFJoint3D`, `HeightMapShape3D`, `HingeJoint3D`, `Joint3D`, `KinematicCollision3D`, `PhysicsBody3D`, `PhysicsCastMotionResult3D`, `PhysicsCollideShapeResult3D`, `PhysicsGetRestInfoResult3D`, `PhysicsIntersectPointResult3D`, `PhysicsIntersectRayResult3D`, `PhysicsIntersectShapeResult3D`, `PhysicsMaterial`, `PhysicsPointQueryParameters3D`, `PhysicsRayQueryParameters3D`, `PhysicsShapeQueryParameters3D`, `PhysicsTestMotionParameters3D`, `PhysicsTestMotionResult3D`, `PinJoint3D`, `RayCast3D`, `RigidBody3D`, `SeparationRayShape3D`, `Shape3D`, `ShapeCast3D`, `SliderJoint3D`, `SphereShape3D`, `SpringArm3D`, `StaticBody3D`, `VehicleBody3D`, `VehicleWheel3D`, `World3D`, `WorldBoundaryShape3D`

### [`shader`](../lib/shader.vamp)

Efectos: brillo, desenfoque, pantalla vieja, o propios.

- **Unity:** `FilterFunction`, `FilterFunctionDefinition`, `FilterParameter`, `FilterParameterDeclaration`, `FilterParameterWriter`, `Shader`, `TextShaderUtilities`
- **Godot:** `BackBufferCopy`, `BlitMaterial`, `CanvasItemMaterial`, `Shader`, `ShaderGlobalsOverride`, `ShaderMaterial`

## Sonido

### [`audio`](../lib/audio.vamp)

Efectos y música WAV y OGG, canales, eco y sala.

- **Unity:** `AudioBehaviour`, `AudioClip`, `AudioConfiguration`, `AudioDistortionFilter`, `AudioEchoFilter`, `AudioFormat`, `AudioHighPassFilter`, `AudioListener`, `AudioLowPassFilter`, `AudioMixer`, `AudioMixerGroup`, `AudioResource`, `AudioReverbFilter`, `AudioReverbZone`, `AudioSettings`, `AudioSettings.Mobile`, `AudioSource`
- **Godot:** `AudioBusLayout`, `AudioEffect`, `AudioEffectAmplify`, `AudioEffectDelay`, `AudioEffectDistortion`, `AudioEffectFilter`, `AudioEffectHighPassFilter`, `AudioEffectInstance`, `AudioEffectLowPassFilter`, `AudioEffectPanner`, `AudioEffectReverb`, `AudioEffectSpectrumAnalyzer`, `AudioEffectSpectrumAnalyzerInstance`, `AudioListener2D`, `AudioListener3D`, `AudioSample`, `AudioSamplePlayback`, `AudioStream`, `AudioStreamGenerator`, `AudioStreamGeneratorPlayback`, `AudioStreamOggVorbis`, `AudioStreamPlayback`, `AudioStreamPlaybackOggVorbis`, `AudioStreamPlaybackPolyphonic`, `AudioStreamPlaybackResampled`, `AudioStreamPlayer`, `AudioStreamPlayer2D`, `AudioStreamPlayer3D`, `AudioStreamPolyphonic`, `AudioStreamWAV`

### [`scene`](../lib/scene.vamp)

Árbol de objetos: padres, hijos y grupos.

- **Unity:** `Area`, `CanvasGroup`, `Group`, `Scene`, `SortingLayer`, `Transform`, `VisualElement`, `VisualElement.Hierarchy`
- **Godot:** `CanvasGroup`, `CanvasItem`, `CanvasLayer`, `MainLoop`, `Marker2D`, `Node`, `Node2D`, `NodePath`, `RemoteTransform2D`, `SceneTree`

### [`physics2d`](../lib/physics2d.vamp)

Física 2D: choques, uniones y rayos.

- **Unity:** `AnchoredJoint2D`, `BoxCollider2D`, `CapsuleCollider2D`, `CircleCollider2D`, `Collider2D`, `ColliderArray2D`, `ColliderDistance2D`, `Collision2D`, `CompositeCollider2D`, `ContactFilter2D`, `ContactPoint2D`, `CustomCollider2D`, `DistanceJoint2D`, `EdgeCollider2D`, `FixedJoint2D`, `FrictionJoint2D`, `HingeJoint2D`, `Joint2D`, `JointAngleLimits2D`, `JointMotor2D`, `JointSuspension2D`, `JointTranslationLimits2D`, `Physics2D`, `PhysicsJobOptions2D`, `PhysicsLowLevelSettings2D`, `PhysicsMaterial2D`, `PhysicsScene2D`, `PhysicsSceneExtensions2D`, `PhysicsShape2D`, `PhysicsShapeGroup2D`, `PhysicsUpdateBehaviour2D`, `PolygonCollider2D`, `RaycastHit2D`, `RelativeJoint2D`, `Rigidbody2D`, `Rigidbody2D.SlideMovement`, `Rigidbody2D.SlideResults`, `SliderJoint2D`, `SpringJoint2D`, `TargetJoint2D`, `TilemapCollider2D`, `WheelJoint2D`
- **Godot:** `AnimatableBody2D`, `Area2D`, `CapsuleShape2D`, `CharacterBody2D`, `CircleShape2D`, `CollisionObject2D`, `CollisionPolygon2D`, `CollisionShape2D`, `ConcavePolygonShape2D`, `ConvexPolygonShape2D`, `DampedSpringJoint2D`, `GrooveJoint2D`, `Joint2D`, `KinematicCollision2D`, `PhysicsBody2D`, `PhysicsCastMotionResult2D`, `PhysicsCollideShapeResult2D`, `PhysicsGetRestInfoResult2D`, `PhysicsIntersectPointResult2D`, `PhysicsIntersectRayResult2D`, `PhysicsIntersectShapeResult2D`, `PhysicsPointQueryParameters2D`, `PhysicsRayQueryParameters2D`, `PhysicsShapeQueryParameters2D`, `PhysicsTestMotionParameters2D`, `PhysicsTestMotionResult2D`, `PinJoint2D`, `RayCast2D`, `RectangleShape2D`, `RigidBody2D`, `SegmentShape2D`, `SeparationRayShape2D`, `Shape2D`, `ShapeCast2D`, `StaticBody2D`, `World2D`, `WorldBoundaryShape2D`

### [`navigation`](../lib/navigation.vamp)

Caminos por zonas y campos de flechas.

- **Unity:** `NavMesh`, `NavMeshAgent`, `NavMeshBuildDebugSettings`, `NavMeshBuildMarkup`, `NavMeshBuildSettings`, `NavMeshBuildSource`, `NavMeshBuilder`, `NavMeshData`, `NavMeshDataInstance`, `NavMeshHit`, `NavMeshLinkData`, `NavMeshLinkInstance`, `NavMeshLocation`, `NavMeshObstacle`, `NavMeshPath`, `NavMeshQuery`, `NavMeshQueryFilter`, `NavMeshTriangulation`, `NavMeshWorld`, `OffMeshLink`, `OffMeshLinkData`, `PolygonId`
- **Godot:** `AStar3D`, `NavigationAgent2D`, `NavigationAgent3D`, `NavigationLink2D`, `NavigationLink3D`, `NavigationMesh`, `NavigationMeshGenerator`, `NavigationMeshSourceGeometryData2D`, `NavigationMeshSourceGeometryData3D`, `NavigationObstacle2D`, `NavigationObstacle3D`, `NavigationPathQueryParameters2D`, `NavigationPathQueryParameters3D`, `NavigationPathQueryResult2D`, `NavigationPathQueryResult3D`, `NavigationPolygon`, `NavigationRegion2D`, `NavigationRegion3D`, `PolygonPathFinder`

### [`animation`](../lib/animation.vamp)

Momentos clave, mezclas y esqueletos.

- **Unity:** `AimConstraint`, `Animation`, `AnimationClip`, `AnimationClipPair`, `AnimationCurve`, `AnimationEvent`, `AnimationEventInfo`, `AnimationInfo`, `AnimationIterationCount`, `AnimationState`, `Animator`, `AnimatorClipInfo`, `AnimatorControllerParameter`, `AnimatorStateInfo`, `AnimatorTransitionInfo`, `AnimatorUtility`, `ConstraintSource`, `Keyframe`, `LookAtConstraint`, `MatchTargetWeightMask`, `Motion`, `ParentConstraint`, `PositionConstraint`, `RotationConstraint`, `ScaleConstraint`, `SpriteBone`, `StateMachineBehaviour`, `UIAnimationClip`, `ValueAnimation`
- **Godot:** `Animation`, `AnimationMixer`, `AnimationNode`, `AnimationNodeAdd2`, `AnimationNodeAdd3`, `AnimationNodeAnimation`, `AnimationNodeBlend2`, `AnimationNodeBlend3`, `AnimationNodeBlendSpace1D`, `AnimationNodeBlendSpace2D`, `AnimationNodeBlendTree`, `AnimationNodeObserver`, `AnimationNodeObserverBlendSpace`, `AnimationNodeObserverOneShot`, `AnimationNodeObserverTransition`, `AnimationNodeOneShot`, `AnimationNodeOutput`, `AnimationNodeStateMachine`, `AnimationNodeStateMachinePlayback`, `AnimationNodeStateMachineTransition`, `AnimationNodeSub2`, `AnimationNodeSync`, `AnimationNodeTimeScale`, `AnimationNodeTimeSeek`, `AnimationNodeTransition`, `AnimationPlayer`, `AnimationRootNode`, `AnimationTree`, `Bone2D`, `CCDIK3D`, `ChainIK3D`, `FABRIK3D`, `IterateIK3D`, `JacobianIK3D`, `JointLimitation3D`, `JointLimitationCone3D`, `Skeleton2D`, `SkeletonIK3D`, `SkeletonModification2D`, `SkeletonModification2DCCDIK`, `SkeletonModification2DFABRIK`, `SkeletonModification2DLookAt`, `SkeletonModification2DPhysicalBones`, `SkeletonModification2DStackHolder`, `SkeletonModification2DTwoBoneIK`, `SkeletonModificationStack2D`, `SplineIK3D`, `TwoBoneIK3D`

### [`tween`](../lib/tween.vamp)

Transiciones suaves.

- **Unity:** `Easing`, `EasingFunction`, `TimeValue`, `TransitionCancelEvent`, `TransitionEndEvent`, `TransitionEventBase`, `TransitionRunEvent`, `TransitionStartEvent`
- **Godot:** `AwaitTweener`, `CallbackTweener`, `Curve`, `CurveTexture`, `CurveXYZTexture`, `IntervalTweener`, `MethodTweener`, `PropertyTweener`, `SubtweenTweener`, `Tween`, `Tweener`

### [`geometry`](../lib/geometry.vamp)

Posiciones, figuras, giros y matrices en 2D y 3D.

- **Unity:** `Angle`, `AngleRangeInfo`, `Bounds`, `BoundsField`, `BoundsInt`, `BoundsIntField`, `GeometryChangedEvent`, `GeometryUtility`, `LineUtility`, `Matrix4x4`, `Plane`, `Pose`, `Quaternion`, `QuaternionEulerField`, `RangeInt`, `Ratio`, `Ray`, `Ray2D`, `Rect`, `RectField`, `RectInt`, `RectIntField`, `RectOffset`, `RectTransform`, `RectTransformUtility`, `RectangleParams`, `Rotate`, `Scale`, `TransformOrigin`, `Translate`, `Vector2`, `Vector2Field`, `Vector2Int`, `Vector2IntField`, `Vector3`, `Vector3Field`, `Vector3Int`, `Vector3IntField`, `Vector4`, `Vector4Field`, `Vertex`
- **Godot:** `AABB`, `Basis`, `Curve2D`, `Geometry2D`, `Geometry3D`, `Path2D`, `PathFollow2D`, `Plane`, `Polygon2D`, `Projection`, `Quaternion`, `Rect2`, `Rect2i`, `Transform2D`, `Transform3D`, `Vector2`, `Vector2i`, `Vector3`, `Vector3i`, `Vector4`, `Vector4i`

### [`grid`](../lib/grid.vamp)

Mapas de casillas y caminos.

- **Unity:** `Grid`, `GridLayout`
- **Godot:** `AStar2D`, `AStarGrid2D`

### [`tilemap`](../lib/tilemap.vamp)

Mapas de casillas hechos con Tiled.

- **Unity:** `ITilemap`, `Tile`, `TileAnimationData`, `TileAnimationEntityIdData`, `TileBase`, `TileChangeData`, `TileData`, `Tilemap`, `Tilemap.PositionArray`, `Tilemap.SpriteArray`, `Tilemap.SyncTile`, `Tilemap.TileArray`, `TilemapRenderer`
- **Godot:** `TileData`, `TileMap`, `TileMapLayer`, `TileMapPattern`, `TileSet`, `TileSetAtlasSource`, `TileSetScenesCollectionSource`, `TileSetSource`

### [`noise`](../lib/noise.vamp)

Ruido para crear mundos.

- **Godot:** `FastNoiseLite`, `Noise`

## Juego

### [`input`](../lib/input.vamp)

Acciones con teclado, ratón y mandos.

- **Unity:** `BlurEvent`, `ButtonsState`, `ClickEvent`, `Clickable`, `Cursor`, `Event`, `FocusChangeDirection`, `FocusController`, `FocusEvent`, `FocusEventBase`, `FocusInEvent`, `FocusOutEvent`, `Focusable`, `Input`, `InputEvent`, `KeyDownEvent`, `KeyUpEvent`, `KeyboardEventBase`, `KeyboardNavigationManipulator`, `ManipulatorActivationFilter`, `MouseCaptureController`, `MouseCaptureEvent`, `MouseCaptureEventBase`, `MouseCaptureOutEvent`, `MouseDownEvent`, `MouseEnterEvent`, `MouseEnterWindowEvent`, `MouseEventBase`, `MouseLeaveEvent`, `MouseLeaveWindowEvent`, `MouseManipulator`, `MouseMoveEvent`, `MouseOutEvent`, `MouseOverEvent`, `MouseUpEvent`, `NavigationCancelEvent`, `NavigationEventBase`, `NavigationMoveEvent`, `NavigationSubmitEvent`, `PointerCancelEvent`, `PointerCaptureEvent`, `PointerCaptureEventBase`, `PointerCaptureHelper`, `PointerCaptureOutEvent`, `PointerDownEvent`, `PointerEnterEvent`, `PointerEventBase`, `PointerId`, `PointerLeaveEvent`, `PointerManipulator`, `PointerMoveEvent`, `PointerOutEvent`, `PointerOverEvent`, `PointerStationaryEvent`, `PointerType`, `PointerUpEvent`, `RootBend`, `RuntimePointerState`, `RuntimePointerState.RaycastHit`, `ScreenPointerState`, `TimerState`, `Touch`, `TouchScreenKeyboard`, `VisualElementFocusChangeDirection`, `VisualElementFocusRing`, `WheelEvent`
- **Godot:** `Input`, `InputEvent`, `InputEventAction`, `InputEventFromWindow`, `InputEventGesture`, `InputEventJoypadButton`, `InputEventJoypadMotion`, `InputEventKey`, `InputEventMagnifyGesture`, `InputEventMouse`, `InputEventMouseButton`, `InputEventMouseMotion`, `InputEventPanGesture`, `InputEventScreenDrag`, `InputEventScreenTouch`, `InputEventShortcut`, `InputEventWithModifiers`, `InputMap`, `Shortcut`, `TouchScreenButton`, `VirtualJoystick`

### [`timer`](../lib/timer.vamp)

Avisos después de un rato.

- **Unity:** `Coroutine`, `Time`, `WaitForEndOfFrame`, `WaitForFixedUpdate`, `WaitForSeconds`, `WaitForSecondsRealtime`, `WaitUntil`, `WaitWhile`, `YieldInstruction`
- **Godot:** `SceneTreeTimer`, `Time`, `Timer`

### [`random`](../lib/random.vamp)

Números al azar.

- **Unity:** `Random`, `Random.State`
- **Godot:** `RandomNumberGenerator`

### [`savegame`](../lib/savegame.vamp)

Guardar y cargar partidas.

- **Unity:** `PlayerPrefs`

### [`localization`](../lib/localization.vamp)

El juego en varios idiomas.

- **Godot:** `Translation`, `TranslationDomain`

### [`network`](../lib/network.vamp)

Partidas en línea, TCP y UDP.

- **Unity:** `Ping`
- **Godot:** `ENetConnection`, `ENetMultiplayerPeer`, `ENetPacketPeer`, `IP`, `MultiplayerAPI`, `MultiplayerPeer`, `MultiplayerSpawner`, `MultiplayerSynchronizer`, `OfflineMultiplayerPeer`, `PacketPeer`, `PacketPeerStream`, `PacketPeerUDP`, `SceneMultiplayer`, `StreamPeer`, `StreamPeerBuffer`, `StreamPeerSocket`, `StreamPeerTCP`

## Datos

### [`json`](../lib/json.vamp)

Leer y escribir JSON.

- **Unity:** `JsonUtility`
- **Godot:** `JSON`, `JSONRPC`

### [`xml`](../lib/xml.vamp)

Leer y escribir XML.

- **Godot:** `XMLParser`

### [`config`](../lib/config.vamp)

Archivos de configuración.

- **Godot:** `ConfigFile`

### [`compression`](../lib/compression.vamp)

Comprimir, y archivos ZIP.

- **Godot:** `StreamPeerGZIP`, `ZIPPacker`, `ZIPReader`

## Textos y números

### [`regex`](../lib/regex.vamp)

Buscar con patrones.

- **Godot:** `RegEx`, `RegExMatch`

### [`math`](../lib/math.vamp)

Raíces, ángulos y redondeo.

- **Unity:** `Curvature`, `FloatComparer`, `Mathf`

## Sistema

### [`filesystem`](../lib/filesystem.vamp)

Carpetas completas.

- **Godot:** `DirAccess`

### [`logging`](../lib/logging.vamp)

Registro de lo que pasa.

- **Unity:** `Debug`, `Debug.StartupLog`, `Logger`
- **Godot:** `Logger`

### [`parallel`](../lib/parallel.vamp)

Hacer varias cosas a la vez.

- **Unity:** `AsyncOperation`, `Awaitable`, `Awaitable.AwaitableAsyncMethodBuilder`, `Awaitable.Awaiter`, `AwaitableCompletionSource`, `MainThreadAwaitable`
- **Godot:** `Thread`

### [`http`](../lib/http.vamp)

Pedir y enviar por internet.

- **Unity:** `DownloadHandler`, `DownloadHandlerAudioClip`, `DownloadHandlerBuffer`, `DownloadHandlerFile`, `DownloadHandlerScript`, `DownloadHandlerTexture`, `DownloadedTextureParams`, `MultipartFormDataSection`, `MultipartFormFileSection`, `UnityHttpMessageHandler`, `UnityWebRequest`, `UnityWebRequestAsyncOperation`, `UnityWebRequestMultimedia`, `UnityWebRequestTexture`, `UploadHandler`, `UploadHandlerFile`, `UploadHandlerRaw`, `WWW`, `WWWForm`
- **Godot:** `HTTPClient`, `HTTPRequest`

### [`hashing`](../lib/hashing.vamp)

Huellas de datos.

- **Unity:** `HashSetPool`
- **Godot:** `HMACContext`, `HashingContext`

## El lenguaje

No hace falta importar nada: listas, diccionarios, textos, `files`, `time`, funciones guardadas como valor y `enum` para los avisos.

- **Unity:** `Assert`, `GenericPool`, `LinkedPool`, `ObjectPool`, `PooledObject`, `UnityEventBase`, `UnityEventQueueSystem`
- **Godot:** `@GDScript`, `@GlobalScope`, `Array`, `Callable`, `Dictionary`, `FileAccess`, `FuzzySearch`, `FuzzySearchMatch`, `PackedByteArray`, `PackedColorArray`, `PackedFloat32Array`, `PackedFloat64Array`, `PackedInt32Array`, `PackedInt64Array`, `PackedStringArray`, `PackedVector2Array`, `PackedVector3Array`, `PackedVector4Array`, `RefCounted`, `Signal`, `String`, `StringName`, `Variant`, `WeakRef`, `bool`, `float`, `int`

## Faltan

### Luz calculada de antemano, reflejos y calcomanías

- **Unity:** `Cubemap`, `CubemapArray`, `DiscLight`, `DynamicGI`, `Flare`, `FlareLayer`, `HDROutputSettings`, `IProbeIntegrator.Result`, `LensFlare`, `LightBakingOutput`, `LightDataGI`, `LightProbeGroup`, `LightProbeOcclusion`, `LightProbeProxyVolume`, `LightProbes`, `LightProbesQuery`, `LightingSettings`, `LightmapData`, `LightmapSettings`, `Lightmapping`, `Projector`, `RectangleLight`, `ReflectionProbe`, `ReflectionProbeBlendInfo`
- **Godot:** `AreaLight3D`, `CameraAttributes`, `CameraAttributesPhysical`, `CameraAttributesPractical`, `CompressedCubemap`, `CompressedCubemapArray`, `Cubemap`, `CubemapArray`, `Decal`, `FogMaterial`, `FogVolume`, `LightmapGI`, `LightmapGIData`, `LightmapProbe`, `Lightmapper`, `PanoramaSkyMaterial`, `PhysicalSkyMaterial`, `ReflectionProbe`, `VoxelGI`, `VoxelGIData`

### Tablas, árboles y ventanas de archivos

- **Unity:** `BaseTreeView`, `BaseTreeViewController`, `CanStartDragArgs`, `Column`, `Columns`, `DefaultMultiColumnTreeViewController`, `DefaultTreeViewController`, `DragAndDropData`, `DragAndDropEventBase`, `DragEnterEvent`, `DragExitedEvent`, `DragLeaveEvent`, `DragPerformEvent`, `DragUpdatedEvent`, `HandleDragAndDropArgs`, `MultiColumnController`, `MultiColumnListView`, `MultiColumnListViewController`, `MultiColumnTreeView`, `MultiColumnTreeViewController`, `SetupDragAndDropArgs`, `SortColumnDescription`, `SortColumnDescriptions`, `StartDragArgs`, `Tree`, `TreeView`, `TreeViewController`, `TreeViewExpansionChangedArgs`, `TreeViewItemData`
- **Godot:** `ColorPicker`, `ColorPickerButton`, `FileDialog`, `MenuBar`, `NativeMenu`, `StatusIndicator`, `Tree`, `TreeItem`

### Música que cambia sola y MP3

- **Unity:** `AudioChorusFilter`, `AudioMixerSnapshot`
- **Godot:** `AudioEffectBandLimitFilter`, `AudioEffectBandPassFilter`, `AudioEffectChorus`, `AudioEffectCompressor`, `AudioEffectEQ`, `AudioEffectEQ10`, `AudioEffectEQ21`, `AudioEffectEQ6`, `AudioEffectHardLimiter`, `AudioEffectHighShelfFilter`, `AudioEffectLimiter`, `AudioEffectLowShelfFilter`, `AudioEffectNotchFilter`, `AudioEffectPhaser`, `AudioEffectPitchShift`, `AudioEffectStereoEnhance`, `AudioStreamInteractive`, `AudioStreamMP3`, `AudioStreamPlaybackInteractive`, `AudioStreamPlaybackPlaylist`, `AudioStreamPlaybackSynchronized`, `AudioStreamPlaylist`, `AudioStreamRandomizer`, `AudioStreamSynchronized`

### Ocultar y simplificar lo lejano

- **Unity:** `BillboardAsset`, `BillboardRenderer`, `BoundingSphere`, `CullingGroup`, `CullingGroupEvent`, `LOD`, `LODGroup`, `Mesh.LodSelectionCurve`, `MeshLodRange`, `OcclusionArea`, `OcclusionPortal`, `SpeedTreeWindAsset`
- **Godot:** `ArrayOccluder3D`, `BoxOccluder3D`, `MultiMesh`, `MultiMeshInstance2D`, `MultiMeshInstance3D`, `Occluder3D`, `OccluderInstance3D`, `OccluderPolygon2D`, `PolygonOccluder3D`, `QuadOccluder3D`, `SphereOccluder3D`, `VisibleOnScreenEnabler3D`, `VisibleOnScreenNotifier3D`

### Texto con formato y editores de código

- **Unity:** `FontFeatureTable`, `GlyphAdjustmentRecord`, `GlyphPairAdjustmentRecord`, `PointerDownLinkTagEvent`, `PointerMoveLinkTagEvent`, `PointerOutLinkTagEvent`, `PointerOverLinkTagEvent`, `PointerUpLinkTagEvent`, `SpriteAsset`, `SpriteCharacter`, `SpriteGlyph`, `TextColorGradient`, `TextStyle`, `TextStyleSheet`, `UnicodeLineBreakingRules`
- **Godot:** `CharFXTransform`, `CodeEdit`, `GraphEdit`, `GraphElement`, `GraphFrame`, `GraphNode`, `RichTextEffect`, `RichTextLabel`, `TextEdit`

### Cadenas de cuerpos articulados y empujes por zona

- **Unity:** `AreaEffector2D`, `ArticulationBody`, `ArticulationDrive`, `ArticulationJacobian`, `ArticulationReducedSpace`, `BuoyancyEffector2D`, `ConstantForce`, `ConstantForce2D`, `ContactPair`, `ContactPairHeader`, `ContactPairPoint`, `Effector2D`, `ImmediateContact`, `ImmediatePhysics`, `ImmediateTransform`, `ModifiableContactPair`, `ModifiableMassProperties`, `PlatformEffector2D`, `PointEffector2D`, `SurfaceEffector2D`

### Partículas en 3D con choques

- **Unity:** `ParticleCollisionEvent`, `ParticleSystem.ColliderData`, `ParticleSystem.CollisionEvent`, `ParticleSystem.CollisionModule`, `ParticleSystem.ExternalForcesModule`, `ParticleSystem.LightsModule`, `ParticleSystem.SubEmittersModule`, `ParticleSystem.TriggerModule`, `ParticleSystemForceField`
- **Godot:** `GPUParticlesAttractor3D`, `GPUParticlesAttractorBox3D`, `GPUParticlesAttractorSphere3D`, `GPUParticlesAttractorVectorField3D`, `GPUParticlesCollision3D`, `GPUParticlesCollisionBox3D`, `GPUParticlesCollisionHeightField3D`, `GPUParticlesCollisionSDF3D`, `GPUParticlesCollisionSphere3D`

### Conexiones cifradas y directas entre jugadores

- **Unity:** `CertificateHandler`
- **Godot:** `AESContext`, `Crypto`, `CryptoKey`, `PacketPeerDTLS`, `StreamPeerTLS`, `StreamPeerUDS`, `TLSOptions`, `UPNP`, `UPNPDevice`, `WebRTCDataChannel`, `WebRTCMultiplayerPeer`, `WebRTCPeerConnection`, `WebSocketMultiplayerPeer`, `WebSocketPeer`, `X509Certificate`

### Video, cámara web y micrófono

- **Unity:** `AudioRenderer`, `Microphone`, `VideoClip`, `VideoPlayer`, `WebCamDevice`, `WebCamTexture`
- **Godot:** `AudioEffectCapture`, `AudioEffectRecord`, `AudioStreamMicrophone`, `CameraFeed`, `CameraTexture`, `VideoStream`, `VideoStreamPlayback`, `VideoStreamPlayer`, `VideoStreamTheora`

### Telas y cuerpos blandos

- **Unity:** `Cloth`, `ClothSkinningCoefficient`, `ClothSphereColliderPair`, `SoftJointLimit`, `SoftJointLimitSpring`
- **Godot:** `SkeletonModification2DJiggle`, `SoftBody3D`, `SpringBoneCollision3D`, `SpringBoneCollisionCapsule3D`, `SpringBoneCollisionPlane3D`, `SpringBoneCollisionSphere3D`, `SpringBoneSimulator3D`

### Realidad virtual y sensores del teléfono

- **Unity:** `AccelerationEvent`, `AndroidInput`, `Compass`, `Gyroscope`, `Handheld`, `LocationInfo`, `LocationService`, `PenData`, `TouchScreenKeyboard.Android`
- **Godot:** `InputEventMIDI`

### Restar y unir sólidos

- **Godot:** `CSGBox3D`, `CSGCombiner3D`, `CSGCylinder3D`, `CSGMesh3D`, `CSGPolygon3D`, `CSGPrimitive3D`, `CSGShape3D`, `CSGSphere3D`, `CSGTorus3D`, `MeshConvexDecompositionSettings`

### Vegetación y pintura de terrenos

- **Unity:** `BrushTransform`, `DetailInstanceTransform`, `DetailPrototype`, `PaintContext`, `PatchExtents`, `SplatPrototype`, `TerrainPaintUtility`, `TreeInstance`, `TreePrototype`, `WindZone`

### Programas que corren en la tarjeta de video

- **Unity:** `ComputeShader`, `CustomRenderTexture`, `CustomRenderTextureManager`, `CustomRenderTextureUpdateZone`
- **Godot:** `VisualShader`, `VisualShaderGroup`

## Para `noir`

Conectar las piezas, cargar recursos y guardar escenas es trabajo del motor.

- **Unity:** `AnimatorOverrideController`, `AsyncInstantiateOperation`, `AsyncInstantiateOperation.Awaiter`, `AttachToPanelEvent`, `Behaviour`, `Binding`, `BindingActivationContext`, `BindingContext`, `BindingId`, `BindingInfo`, `BindingResult`, `Component`, `ComponentBindingDispatcher`, `ConverterGroup`, `ConverterGroups`, `CreateSceneParameters`, `CustomBinding`, `DataBinding`, `DataSourceContext`, `DataSourceContextChanged`, `DetachFromPanelEvent`, `DictionaryIgnoredEntries`, `DictionaryPool`, `DownloadHandlerAssetBundle`, `ExpressionEvaluator`, `FontAsset`, `FontAssetCreationEditorSettings`, `GameObject`, `Gizmos`, `GridBrushBase`, `InstantiateParameters`, `LazyLoadReference`, `LoadSceneParameters`, `LocalizationAsset`, `MonoBehaviour`, `Object`, `PanelChangedEventBase`, `PanelInputConfiguration`, `PanelRenderer`, `PanelSettings`, `PanelTextSettings`, `ParameterBinding`, `PropertyChangedEvent`, `RenderSettings`, `ResourceRequest`, `Resources`, `ResourcesAPI`, `RuntimeAnimatorController`, `SceneManager`, `SceneManagerAPI`, `SceneUtility`, `ScriptableObject`, `SpriteAtlasManager`, `SpriteAtlasRuntimeConfig`, `TextAsset`, `ThemeStyleSheet`, `UIDocument`, `UQuery`, `UQueryBuilder`, `UQueryState`, `UnityWebRequestAssetBundle`, `VisualTreeAsset`
- **Godot:** `BoneMap`, `Expression`, `GridMap`, `ImporterMesh`, `ImporterMeshInstance3D`, `MeshLibrary`, `Node3DGizmo`, `PCKPacker`, `PackedScene`, `ProjectSettings`, `Resource`, `ResourcePreloader`, `RetargetModifier3D`, `ScenePaint2DEditor`, `SceneReplicationConfig`, `SceneState`, `SkeletonProfile`, `SkeletonProfileHumanoid`, `UndoRedo`
