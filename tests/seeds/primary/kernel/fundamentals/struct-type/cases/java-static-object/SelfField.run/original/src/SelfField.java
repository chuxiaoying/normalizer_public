class SelfField {
    SelfField next;
    int value;

    static int run(int x) {
        SelfField m = new SelfField();
        m.value = x;
        return m.next == null ? x : 0;
    }
}
