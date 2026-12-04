record Caption<T>(T text) {
    Caption(T text) { this.text = text; }
}
class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();
    int add(int value) {
        Caption<String> caption = new Caption<String>("ready");
        return caption.text() == null ? 0 : value + 1;
    }
}
