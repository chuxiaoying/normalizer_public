class Meter {
    int read() { return 5; }
}

class TicketCode {
    static int readValid(int value) {
        Meter meter = new Meter();
        return (meter).read() + value;
    }
}
