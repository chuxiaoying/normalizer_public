class Ticket {}

class Entry {
    // 业务只观察转换是否成功，不区分宿主异常类型或消息。
    static String read() {
        Object value = new Ticket();
        return (String) value;
    }
}
