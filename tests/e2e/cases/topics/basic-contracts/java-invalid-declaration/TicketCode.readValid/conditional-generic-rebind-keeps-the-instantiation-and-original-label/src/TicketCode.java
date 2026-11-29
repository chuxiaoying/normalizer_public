class Approval<T> {
    final T label;
    Approval(T label) { this.label = label; }
}
class TicketCode {
    static String readValid(boolean expedited) {
        Approval<String> original = new Approval<String>("regular");
        Approval<String> selected = original;
        selected = expedited ? new Approval<String>("priority") : original;
        return original.label + "/" + selected.label;
    }
}
