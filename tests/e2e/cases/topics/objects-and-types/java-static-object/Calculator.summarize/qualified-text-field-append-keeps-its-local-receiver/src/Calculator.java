import normalizer.intrinsics.N;

class Calculator {
    @N.Nullable
    static String summarize(boolean enabled, String suffix) {
        if (!enabled) return null;
        Label label = new Label("order: ");
        label.append(suffix);
        return label.text;
    }
}

final class Label {
    String text;
    Label(String initial) { this.text = initial; }
    void append(String suffix) { this.text += suffix; }
}
