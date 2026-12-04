class Host {
    static native int unread(int value);
}

class TicketCode {
    static int readValid(int value) {
        if (false) {
            return Host.unread(++value);
        }
        return value;
    }
}
