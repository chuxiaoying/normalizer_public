class NoticeFlag { boolean urgent; }
class BillReport {
    static int countAccounts() {
        NoticeFlag[] live;
        /* @normalizer-ir live = from live_notice as n yield { urgent: n.is_urgent } */
        NoticeFlag[] archived;
        /* @normalizer-ir archived = from archived_notice as n yield { urgent: n.is_urgent } */
        int count;
        /* @normalizer-ir count = count distinct union live.urgent, archived.urgent */
        return count;
    }
}
