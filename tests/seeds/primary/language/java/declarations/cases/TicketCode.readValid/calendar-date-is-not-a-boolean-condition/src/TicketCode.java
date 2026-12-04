import java.time.LocalDate;
class TicketCode {
    static int readValid(LocalDate date) {
        if (date) return 1;
        return 0;
    }
}
