import java.time.LocalDate;

class TicketCode {
    static LocalDate readValid(boolean useLater, LocalDate first, LocalDate later) {
        LocalDate selected = first;
        if (useLater) selected = later;
        return selected;
    }
}
