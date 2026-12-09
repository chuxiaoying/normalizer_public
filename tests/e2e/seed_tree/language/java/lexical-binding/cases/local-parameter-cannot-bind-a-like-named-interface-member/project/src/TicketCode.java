interface Format {
    static int score() { return 1; }
}
class TicketCode {
    static int readValid(int Format) {
        return Format.score();
    }
}
