interface SourceDetails { private int supplemental(); default int fee() { return 3; } }
class TicketCode { static int readValid(int value) { return value; } }
