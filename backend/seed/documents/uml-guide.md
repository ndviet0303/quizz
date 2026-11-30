# Hướng dẫn ôn tập UML

UML (Unified Modeling Language) là ngôn ngữ mô hình hóa thống nhất, dùng để mô tả cấu trúc và hành vi của hệ thống phần mềm bằng các sơ đồ. Khi ôn tập, hãy nhớ rằng UML chia sơ đồ thành hai nhóm chính: sơ đồ cấu trúc mô tả hệ thống gồm những gì, còn sơ đồ hành vi mô tả hệ thống làm gì theo thời gian.

Sơ đồ lớp (class diagram) là sơ đồ cấu trúc quan trọng nhất. Mỗi lớp được vẽ thành một hình chữ nhật chia ba ngăn: tên lớp, thuộc tính và phương thức. Hãy luyện đọc nhanh ba ngăn này trước, vì phần lớn câu hỏi trắc nghiệm về sơ đồ lớp bắt đầu từ việc xác định đúng thuộc tính và phương thức của một lớp.

Các mối quan hệ giữa lớp gồm kết hợp (association), tập hợp (aggregation), hợp thành (composition), kế thừa (generalization) và phụ thuộc (dependency). Điểm dễ nhầm nhất là tập hợp và hợp thành: với hợp thành, đối tượng thành phần không thể tồn tại độc lập khi đối tượng chứa nó bị hủy, còn với tập hợp thì có thể.

Sơ đồ tuần tự (sequence diagram) mô tả cách các đối tượng trao đổi thông điệp theo thứ tự thời gian từ trên xuống dưới. Mỗi đối tượng có một đường sống (lifeline), thông điệp đồng bộ vẽ bằng mũi tên liền đầu đặc, thông điệp trả về vẽ bằng mũi tên đứt nét. Mẹo ôn tập là luôn đọc sơ đồ theo thứ tự từ trên xuống và gọi tên từng thông điệp.

Trong sơ đồ tuần tự, các khung kết hợp (combined fragment) như alt, opt và loop biểu diễn rẽ nhánh, tùy chọn và lặp. Khung alt tương ứng với cấu trúc if-else, khung opt tương ứng với if không có else, còn khung loop lặp lại phần bên trong cho đến khi điều kiện bảo vệ (guard) không còn thỏa mãn.

Sơ đồ trạng thái (state machine diagram) mô tả vòng đời của một đối tượng qua các trạng thái và các chuyển tiếp do sự kiện kích hoạt. Mỗi chuyển tiếp có dạng sự kiện [điều kiện] / hành động. Hãy chú ý trạng thái khởi đầu là chấm đen đặc và trạng thái kết thúc là chấm đen có viền tròn bao quanh.

Một trạng thái còn có thể có hành động vào (entry), hành động ra (exit) và hoạt động trong trạng thái (do). Câu hỏi thường gặp là hỏi hành động nào được thực hiện trước khi chuyển sang trạng thái mới: thứ tự đúng là hành động ra của trạng thái cũ, rồi hành động của chuyển tiếp, rồi hành động vào của trạng thái mới.

Sơ đồ hoạt động (activity diagram) mô tả luồng công việc hoặc thuật toán gồm các hành động, nút quyết định, nút rẽ nhánh song song (fork) và nút hợp nhất (join). Khác với sơ đồ trạng thái, sơ đồ hoạt động tập trung vào dòng điều khiển giữa các hành động, và các làn bơi (swimlane) cho biết ai chịu trách nhiệm cho từng hành động.

Để ôn tập hiệu quả, hãy dùng phương pháp nhắc lại chủ động: che đáp án và tự vẽ lại từng loại sơ đồ từ một mô tả bằng lời, sau đó mới làm các bộ câu hỏi trắc nghiệm UML trong thư viện. Những câu làm sai nên được đưa vào phần ôn câu hay sai để lặp lại cách quãng cho đến khi bạn trả lời đúng ổn định.
