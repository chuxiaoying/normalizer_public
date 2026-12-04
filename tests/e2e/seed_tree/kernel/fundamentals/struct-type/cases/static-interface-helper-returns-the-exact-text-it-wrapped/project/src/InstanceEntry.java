record Caption<T>(T text) {
    Caption(T text) { this.text = text; }
}
interface CaptionReader {
    static String read(String requested) {
        Caption<String> caption = new Caption<String>(requested);
        return caption.text();
    }
}
class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry();
    String add(String requested) {
        return CaptionReader.read(requested);
    }
}
