// os ícones do Font Awesome Free que o shell usa. O pacote inteiro está em assets/fontawesome (solid,
// regular e brands, com a licença); cada linha daqui põe um deles dentro do programa.
//
// Para usar um ícone novo: ache o nome em https://fontawesome.com/search?o=r&m=free (o mesmo nome do
// arquivo), some uma linha abaixo e desenhe com `glyph::fa(fa::NOME, largura, altura, cor)`.
// O caminho da macro é relativo a este arquivo.
macro_rules! icons {
    ($($name:ident = $path:literal;)*) => {
        $(
            pub const $name: &str = include_str!(concat!("../assets/fontawesome/", $path, ".svg"));
        )*
    };
}

icons! {
    RIGHT_TO_BRACKET = "solid/right-to-bracket";
    CIRCLE_PLAY = "solid/circle-play";
    CALENDAR_DAYS = "solid/calendar-days";
    SLIDERS = "solid/sliders";
    GEAR = "solid/gear";
    ROCKET = "solid/rocket";
    SHAPES = "solid/shapes";
    CHEVRON_RIGHT = "solid/chevron-right";
    CHEVRON_LEFT = "solid/chevron-left";
    CHEVRON_DOWN = "solid/chevron-down";
    CHEVRON_UP = "solid/chevron-up";
    XMARK = "solid/xmark";
    CHECK = "solid/check";
    TRIANGLE_EXCLAMATION = "solid/triangle-exclamation";
    BELL = "solid/bell";
    CLIPBOARD = "solid/clipboard";
    IMAGE = "solid/image";
    WIFI = "solid/wifi";
    POWER_OFF = "solid/power-off";
    GLOBE = "solid/globe";
    TV = "solid/tv";
    MUSIC = "solid/music";
    CLOSED_CAPTIONING = "solid/closed-captioning";
    FILE_LINES = "solid/file-lines";
    CODE = "solid/code";
    GAMEPAD = "solid/gamepad";
    GRIP = "solid/grip";
    LOCK = "solid/lock";
    VOLUME_HIGH = "solid/volume-high";
    TABLE_COLUMNS = "solid/table-columns";
    TABLE_CELLS_LARGE = "solid/table-cells-large";
    TABLE_LIST = "solid/table-list";
    LAYER_GROUP = "solid/layer-group";
    WINDOW_RESTORE = "solid/window-restore";
    WINDOW_MAXIMIZE = "solid/window-maximize";
    THUMBTACK = "solid/thumbtack";
    EXPAND = "solid/expand";
    CROSSHAIRS = "solid/crosshairs";
    MINUS = "solid/minus";
    PLUS = "solid/plus";
    ROTATE_LEFT = "solid/rotate-left";
    VOLUME_XMARK = "solid/volume-xmark";
    MICROPHONE = "solid/microphone";
    MICROPHONE_SLASH = "solid/microphone-slash";
    PLAY = "solid/play";
    PAUSE = "solid/pause";
    BACKWARD_STEP = "solid/backward-step";
    FORWARD_STEP = "solid/forward-step";
    MOON = "solid/moon";
    RIGHT_FROM_BRACKET = "solid/right-from-bracket";
    ROTATE_RIGHT = "solid/rotate-right";
    PALETTE = "solid/palette";
    SUN = "solid/sun";
    CLOUD_SUN = "solid/cloud-sun";
    CLOUD = "solid/cloud";
    SMOG = "solid/smog";
    CLOUD_RAIN = "solid/cloud-rain";
    SNOWFLAKE = "solid/snowflake";
    CLOUD_BOLT = "solid/cloud-bolt";
    ETHERNET = "solid/ethernet";
    BELL_SLASH = "solid/bell-slash";
    CAMERA = "solid/camera";
    BLUETOOTH = "brands/bluetooth-b";
}
