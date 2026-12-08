// 接口接收类型待定的值。调用方区分 InvalidInput，并读取其消息。
class InvalidInput extends IllegalArgumentException {
    InvalidInput(String message) { super(message); }
}

class Entry {
    static String read(Object value) {
        if (value instanceof String text) return text;
        throw new InvalidInput("Expected text");
    }
}
