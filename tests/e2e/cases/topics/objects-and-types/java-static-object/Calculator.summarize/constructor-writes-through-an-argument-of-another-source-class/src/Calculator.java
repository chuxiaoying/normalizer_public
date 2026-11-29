class Settings {
    int start;
}
class Box {
    Box(Settings shared, int value) {
        shared.start = value;
    }
}
class Calculator {
    static int summarize(int value) {
        Settings settings = new Settings();
        Box box = new Box(settings, value);
        return settings.start;
    }
}
