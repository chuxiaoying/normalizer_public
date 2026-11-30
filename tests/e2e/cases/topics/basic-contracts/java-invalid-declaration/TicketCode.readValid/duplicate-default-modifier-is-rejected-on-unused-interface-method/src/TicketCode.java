class TicketCode {
    static int readValid(int value) { return value; }
}
interface SourceDefaults {
    default default int label() { return 1; }
}
