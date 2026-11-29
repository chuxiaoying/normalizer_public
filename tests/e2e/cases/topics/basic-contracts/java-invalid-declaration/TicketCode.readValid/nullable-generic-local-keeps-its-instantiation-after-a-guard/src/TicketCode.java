class Approval<T> {
    final T label;
    Approval(T label) { this.label = label; }
}
class TicketCode {
    static String readValid(boolean expedited) {
        Approval<String> approval = null;
        if (expedited) approval = new Approval<String>("priority");
        if (approval == null) return "manual";
        return approval.label + "/dispatch";
    }
}
