import normalizer.intrinsics.N;

class Calculator {
    @N.Nullable
    static String summarize(boolean enabled, String suffix) {
        Label label = new Label();
        if (enabled) label.text = suffix;
        return label.text;
    }
}

final class Label { String text; }
