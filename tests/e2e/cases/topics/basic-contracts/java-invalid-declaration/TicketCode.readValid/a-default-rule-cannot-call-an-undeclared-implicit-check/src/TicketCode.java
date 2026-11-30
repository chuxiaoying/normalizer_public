interface FeeRule {
    default int read(int value) {
        return checkedValue(value);
    }
}

class TicketCode implements FeeRule {
    static int readValid(int value) {
        FeeRule rule = new TicketCode();
        return rule.read(value);
    }
}
