record OrderNotice(String caption) {}

class Entry {
    static String read(boolean structured) {
        Object label = structured ? new OrderNotice("priority order") : "unstructured";
        if (label instanceof OrderNotice notice) {
            return notice.caption();
        }
        return "standard order";
    }
}
