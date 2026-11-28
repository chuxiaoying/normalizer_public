class Calculator {
    static String summarize(String title) {
        return new Caption(title).title();
    }
}
record Caption(String title) {
    public java.lang.String title() { return "caption: " + title; }
}
