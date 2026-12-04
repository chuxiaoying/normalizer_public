import normalizer.intrinsics.N;

interface Label {
    String read();
}

class PrintedLabel implements Label {
    @N.Nullable
    public String read() {
        return "label";
    }
}

class Billing {
    static String readLabel() {
        Label label = new PrintedLabel();
        return label.read();
    }
}
