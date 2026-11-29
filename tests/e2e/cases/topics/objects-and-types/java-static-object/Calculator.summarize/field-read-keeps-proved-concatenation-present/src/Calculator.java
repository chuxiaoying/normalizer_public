class Calculator {
    static String summarize(String suffix) {
        return new Label("order: " + suffix).text;
    }
}
final class Label {
    final String text;
    Label(String text) { this.text = text; }
}
