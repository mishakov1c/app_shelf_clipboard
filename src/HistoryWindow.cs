using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;

namespace ClipboardPlugin;

internal sealed class HistoryWindow : Window
{
    private readonly string directory;
    private readonly bool english;
    private readonly Func<string> monitorStatus;
    private readonly Func<long> revision;
    private readonly Func<long> monitorCount;
    private readonly Action<Action<HistoryStore>> mutateHistory;
    private readonly SemaphoreSlim renderGate=new(1,1);
    private CancellationTokenSource? renderWork;
    private string? readError;
    private readonly TextBox search=new(){MinWidth=180};
    private readonly ComboBox filter=new(){MinWidth=110};
    private readonly CheckBox onlyFavorite=new(),onlyPinned=new();
    private readonly ListView list=new();
    private readonly Grid content=new();
    private readonly ColumnDefinition detailsColumn=new(){Width=new GridLength(1,GridUnitType.Star),MinWidth=220};
    private readonly ColumnDefinition dividerColumn=new(){Width=new GridLength(6)};
    private readonly ComboBox formats=new();
    private readonly TextBlock info=new(){TextWrapping=TextWrapping.Wrap},status=new(){TextWrapping=TextWrapping.Wrap};
    private readonly TextBox text=new(){IsReadOnly=true,TextWrapping=TextWrapping.Wrap,AcceptsReturn=true,
        VerticalScrollBarVisibility=ScrollBarVisibility.Auto,HorizontalScrollBarVisibility=ScrollBarVisibility.Auto};
    private readonly Image image=new(){Stretch=Stretch.Uniform,MaxHeight=1600};
    private readonly ScrollViewer imageScroll=new(){VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
    private readonly Button pin=new(),favorite=new(),delete=new(),saveImage=new(),togglePreview=new(),clear=new(),clearAll=new();
    private readonly DispatcherTimer debounce=new(){Interval=TimeSpan.FromMilliseconds(350)},refresh=new(){Interval=TimeSpan.FromSeconds(1)};
    private CancellationTokenSource? listWork,previewWork;
    private IReadOnlyList<ClipPart>? selectedParts;
    private BitmapSource? bitmap;
    private bool closed,busy,applying,previewVisible=true;
    private long lastRevision=-1;
    private string? selectedKey;
    private string T(string ru,string en)=>english?en:ru;
    private string Db=>Path.Combine(directory,"history.sqlite3");
    private sealed record Filter(string Label,ClipFormats Flag){public override string ToString()=>Label;}
    private sealed record Item(HistoryEntry Entry,string Summary,string Kind,string Time,string Source,string Marks);
    private sealed record FormatOption(ClipPart Part,string Label){public override string ToString()=>Label;}
    private static void Id(FrameworkElement c,string id)=>System.Windows.Automation.AutomationProperties.SetAutomationId(c,id);
    internal HistoryWindow(string directory,bool english,Func<string> monitorStatus,Func<long> revision,Func<long> monitorCount,Action<Action<HistoryStore>> mutateHistory)
    {
        this.directory=directory;this.english=english;this.monitorStatus=monitorStatus;this.revision=revision;this.monitorCount=monitorCount;this.mutateHistory=mutateHistory;
        Title=T("AppShelf — Буфер обмена","AppShelf — Clipboard");
        Width=1000;Height=650;MinWidth=550;MinHeight=420;WindowStartupLocation=WindowStartupLocation.CenterScreen;
        Background=new SolidColorBrush(Color.FromRgb(17,24,39));Foreground=Brushes.White;FontFamily=new FontFamily("Segoe UI");
        var root=new DockPanel{Margin=new Thickness(14)};
        var top=new StackPanel();DockPanel.SetDock(top,Dock.Top);root.Children.Add(top);
        top.Children.Add(new TextBlock{Text=T("История буфера обмена","Clipboard history"),FontSize=23,Margin=new Thickness(0,0,0,6)});
        top.Children.Add(new TextBlock{Text=T("Разработка 0.3.0. Запись только после явного включения; история не зашифрована.",
            "Development 0.3.0. Recording requires explicit consent; history is not encrypted."),TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,0,0,8)});
        var filters=new WrapPanel{Margin=new Thickness(0,0,0,8)};top.Children.Add(filters);
        Id(search,"HistorySearch");search.ToolTip=T("Поиск по содержимому и источнику","Search content and source");filters.Children.Add(search);
        foreach(var f in new[]{new Filter(T("Все типы","All types"),0),new Filter(T("Текст","Text"),ClipFormats.Text),
            new Filter("HTML",ClipFormats.Html),new Filter("RTF",ClipFormats.Rtf),new Filter(T("Изображения","Images"),ClipFormats.Image),
            new Filter(T("Файлы","Files"),ClipFormats.Files),new Filter(T("Ссылки","Links"),ClipFormats.Link)})filter.Items.Add(f);
        Id(filter,"HistoryTypeFilter");filter.SelectedIndex=0;filter.Margin=new Thickness(8,0,0,0);filters.Children.Add(filter);
        onlyFavorite.Content=T("Избранное","Favorites");onlyPinned.Content=T("Закреплённые","Pinned");
        foreach(var c in new[]{onlyFavorite,onlyPinned}){c.Foreground=Brushes.White;c.Margin=new Thickness(10,4,0,0);filters.Children.Add(c);}
        Id(onlyFavorite,"HistoryFavorites");Id(onlyPinned,"HistoryPinned");Id(togglePreview,"HistoryTogglePreview");Id(status,"HistoryStatus");
        togglePreview.Content=T("Скрыть просмотр","Hide preview");togglePreview.Click+=(_,_)=>TogglePreview();
        filters.Children.Add(togglePreview);togglePreview.Margin=new Thickness(8,0,0,0);
        var bottom=new WrapPanel{Margin=new Thickness(0,8,0,0)};DockPanel.SetDock(bottom,Dock.Bottom);root.Children.Add(bottom);
        foreach(var b in new[]{pin,favorite,delete,clear,clearAll,saveImage}){b.Padding=new Thickness(8,4,8,4);b.Margin=new Thickness(0,0,6,4);bottom.Children.Add(b);}
        pin.Content=T("Закрепить","Pin");favorite.Content=T("В избранное","Favorite");delete.Content=T("Удалить","Delete");
        clear.Content=T("Очистить незакреплённые","Clear unpinned");clearAll.Content=T("Очистить всё","Clear all");saveImage.Content=T("Сохранить PNG","Save PNG");
        Id(pin,"HistoryPin");Id(favorite,"HistoryFavorite");Id(delete,"HistoryDelete");Id(clear,"HistoryClear");Id(clearAll,"HistoryClearAll");Id(saveImage,"HistorySaveImage");
        pin.Click+=async (_,_)=>{if(list.SelectedItem is Item i)await Mutate(s=>s.SetFlag(i.Entry.Key,true,!i.Entry.Pinned));};
        favorite.Click+=async (_,_)=>{if(list.SelectedItem is Item i)await Mutate(s=>s.SetFlag(i.Entry.Key,false,!i.Entry.Favorite));};
        delete.Click+=async (_,_)=>{if(list.SelectedItem is Item i&&Confirm(T("Удалить выбранную запись?","Delete selected entry?")))await Mutate(s=>s.Delete(i.Entry.Key));};
        clear.Click+=async (_,_)=>{if(Confirm(T("Удалить все незакреплённые записи?","Delete all unpinned entries?")))await Mutate(s=>s.Clear(false));};
        clearAll.Click+=async (_,_)=>{if(Confirm(T("Удалить всю историю, включая закреплённые записи?","Delete all history, including pinned entries?")))await Mutate(s=>s.Clear(true));};
        saveImage.Click+=(_,_)=>ExportImage();
        var close=new Button{Content=T("Закрыть","Close"),Padding=new Thickness(10,4,10,4),Margin=new Thickness(0,0,0,4)};
        Id(close,"HistoryClose");close.Click+=(_,_)=>Close();bottom.Children.Add(close);
        DockPanel.SetDock(status,Dock.Bottom);root.Children.Add(status);
        content.ColumnDefinitions.Add(new ColumnDefinition{Width=new GridLength(1.4,GridUnitType.Star),MinWidth=260});
        content.ColumnDefinitions.Add(dividerColumn);content.ColumnDefinitions.Add(detailsColumn);root.Children.Add(content);
        list.SelectionMode=SelectionMode.Single;Id(list,"HistoryList");VirtualizingPanel.SetIsVirtualizing(list,true);
        VirtualizingPanel.SetVirtualizationMode(list,VirtualizationMode.Recycling);ScrollViewer.SetCanContentScroll(list,true);
        var view=new GridView();list.View=view;
        void Col(string header,string binding,double width)=>view.Columns.Add(new GridViewColumn{Header=header,DisplayMemberBinding=new Binding(binding),Width=width});
        Col(T("Запись","Entry"),"Summary",240);Col(T("Тип","Type"),"Kind",100);Col(T("Время","Time"),"Time",125);
        Col(T("Источник","Source"),"Source",110);Col(T("Отметки","Marks"),"Marks",70);
        content.Children.Add(list);
        var splitter=new GridSplitter{Width=6,HorizontalAlignment=HorizontalAlignment.Stretch,VerticalAlignment=VerticalAlignment.Stretch,Background=Brushes.SlateGray};
        Grid.SetColumn(splitter,1);content.Children.Add(splitter);
        var details=new DockPanel{Margin=new Thickness(8,0,0,0)};Grid.SetColumn(details,2);content.Children.Add(details);
        DockPanel.SetDock(info,Dock.Top);details.Children.Add(info);DockPanel.SetDock(formats,Dock.Top);details.Children.Add(formats);
        formats.Margin=new Thickness(0,6,0,6);Id(formats,"HistoryPreviewFormat");Id(text,"HistoryPreviewText");Id(image,"HistoryPreviewImage");
        var previews=new Grid();details.Children.Add(previews);previews.Children.Add(text);imageScroll.Content=image;previews.Children.Add(imageScroll);imageScroll.Visibility=Visibility.Collapsed;
        search.MaxLength=256;search.TextChanged+=(_,_)=>Schedule();
        filter.SelectionChanged+=(_,_)=>Schedule();
        onlyFavorite.Checked+=(_,_)=>Schedule();onlyFavorite.Unchecked+=(_,_)=>Schedule();
        onlyPinned.Checked+=(_,_)=>Schedule();onlyPinned.Unchecked+=(_,_)=>Schedule();
        list.SelectionChanged+=async (_,_)=>{if(!applying){selectedKey=(list.SelectedItem as Item)?.Entry.Key;await LoadPreview();}};
        formats.SelectionChanged+=async (_,_)=>await RenderSelected();
        PreviewKeyDown+=(_,e)=>{if(e.Key==Key.Escape){Close();e.Handled=true;}};
        debounce.Tick+=async (_,_)=>{debounce.Stop();await LoadList();};
        refresh.Tick+=async (_,_)=>{
            UpdateStatus();
            long next=revision();
            if(next!=lastRevision&&!busy&&listWork==null){lastRevision=next;await LoadList();}
        };
        Content=root;UpdateButtons();UpdateStatus();
        Loaded+=async (_,_)=>{lastRevision=revision();refresh.Start();await LoadList();};
        Closed+=(_,_)=>{closed=true;refresh.Stop();debounce.Stop();listWork?.Cancel();previewWork?.Cancel();renderWork?.Cancel();formats.ItemsSource=null;selectedParts=null;bitmap=null;image.Source=null;text.Clear();list.ItemsSource=null;};
    }
    private bool Confirm(string message)=>MessageBox.Show(this,message,Title,MessageBoxButton.YesNo,MessageBoxImage.Warning,MessageBoxResult.No)==MessageBoxResult.Yes;
    private void Schedule(){if(closed)return;listWork?.Cancel();debounce.Stop();debounce.Start();}
    private void UpdateStatus()
    {
        string label=monitorStatus() switch{"on"=>T("Запись включена","Recording on"),"starting"=>T("Запуск","Starting"),
            "stopping"=>T("Остановка","Stopping"),"error"=>T("Ошибка записи","Recording error"),_=>T("Запись выключена","Recording off")};
        string value=label+" · "+T("Показано: ","Shown: ")+list.Items.Count+(busy?" · "+T("Обработка…","Working…"):"");
        if(readError!=null)value+=" · "+readError;
        if(status.Text!=value)status.Text=value;
    }
    private string Kind(ClipFormats f)=>string.Join(" / ",new[]{
        (ClipFormats.Text,T("Текст","Text")),(ClipFormats.Html,"HTML"),(ClipFormats.Rtf,"RTF"),
        (ClipFormats.Image,T("Изображение","Image")),(ClipFormats.Files,T("Файлы","Files")),(ClipFormats.Link,T("Ссылка","Link"))}
        .Where(x=>(f&x.Item1)!=0).Select(x=>x.Item2));
    private async Task LoadList()
    {
        if(closed||busy)return;
        listWork?.Cancel();var cts=new CancellationTokenSource();listWork=cts;
        string query=search.Text.Trim();var flag=(filter.SelectedItem as Filter)?.Flag??0;
        bool fav=onlyFavorite.IsChecked==true,pinned=onlyPinned.IsChecked==true;
        try
        {
            var entries=await Task.Run(()=>{
                if(!File.Exists(Db))return Array.Empty<HistoryEntry>();
                using var store=new HistoryStore(directory);
                return store.List(query,flag,fav,pinned,cts.Token).ToArray();
            },cts.Token);
            if(closed||cts.IsCancellationRequested||listWork!=cts)return;
            string? old=selectedKey;
            var items=entries.Select(e=>new Item(e,string.IsNullOrWhiteSpace(e.Summary)?Kind(e.Formats):e.Summary,Kind(e.Formats),
                DateTimeOffset.FromUnixTimeMilliseconds(e.Captured).ToLocalTime().ToString("g"),e.Source,(e.Pinned?"📌 ":"")+(e.Favorite?"★":""))).ToArray();
            applying=true;list.ItemsSource=items;list.SelectedItem=items.FirstOrDefault(i=>i.Entry.Key==old);applying=false;
            selectedKey=(list.SelectedItem as Item)?.Entry.Key;readError=null;UpdateButtons();UpdateStatus();
            if(selectedKey!=old||selectedParts==null)await LoadPreview();
            else if(list.SelectedItem is Item item)UpdateInfo(item);
        }
        catch(OperationCanceledException){}
        catch{if(!closed&&!cts.IsCancellationRequested){readError=T("Не удалось прочитать историю.","Could not read history.");UpdateStatus();lastRevision=-1;}}
        finally{if(listWork==cts)listWork=null;cts.Dispose();}
    }
    private void ResetPreview()
    {
        renderWork?.Cancel();selectedParts=null;bitmap=null;image.Source=null;text.Clear();formats.ItemsSource=null;info.Text="";
        imageScroll.Visibility=Visibility.Collapsed;text.Visibility=Visibility.Visible;UpdateButtons();
    }
    private async Task LoadPreview()
    {
        previewWork?.Cancel();ResetPreview();
        if(closed||!previewVisible||list.SelectedItem is not Item item)return;
        var cts=new CancellationTokenSource();previewWork=cts;
        try
        {
            string key=item.Entry.Key;
            var parts=await Task.Run(()=>{if(!File.Exists(Db))return null;using var store=new HistoryStore(directory);return store.Read(key);},cts.Token);
            if(closed||cts.IsCancellationRequested||selectedKey!=key||!previewVisible)return;
            selectedParts=parts;
            if(parts==null){info.Text=T("Запись больше недоступна.","Entry no longer available.");return;}
            UpdateInfo(item);
            formats.ItemsSource=parts.OrderBy(p=>p.Format=="unicode"?0:p.Format=="files"?1:2)
                .Select(p=>new FormatOption(p,p.Format switch{"unicode"=>T("Текст","Text"),"files"=>T("Пути файлов","File paths"),_=>p.Format.ToUpperInvariant()})).ToArray();
            formats.SelectedIndex=0;
        }
        catch(OperationCanceledException){}
        catch{if(!closed&&!cts.IsCancellationRequested)info.Text=T("Ошибка чтения записи.","Could not read entry.");}
        finally{if(previewWork==cts)previewWork=null;cts.Dispose();}
    }
    private void UpdateInfo(Item item)
    {
        info.Text=Kind(item.Entry.Formats)+" · "+item.Time+" · "+item.Source+" · "+item.Entry.Bytes.ToString("N0")+" B";
        if(bitmap!=null)info.Text+="\n"+bitmap.PixelWidth+" × "+bitmap.PixelHeight+" px";
    }
    private async Task RenderSelected()
    {
        renderWork?.Cancel();
        bitmap=null;image.Source=null;text.Clear();imageScroll.Visibility=Visibility.Collapsed;text.Visibility=Visibility.Visible;UpdateButtons();
        if(closed||!previewVisible||formats.SelectedItem is not FormatOption option)return;
        var cts=new CancellationTokenSource();renderWork=cts;bool entered=false;
        try
        {
            await renderGate.WaitAsync(cts.Token);entered=true;cts.Token.ThrowIfCancellationRequested();
            var part=option.Part;
            if(part.Format is "png" or "dib" or "dibv5")
            {
                var decoded=await Task.Run(()=>ImagePreview.Decode(part));
                if(closed||cts.IsCancellationRequested||!previewVisible||!ReferenceEquals(formats.SelectedItem,option))return;
                bitmap=decoded;image.Source=decoded;text.Visibility=Visibility.Collapsed;imageScroll.Visibility=Visibility.Visible;
                info.Text=info.Text.Split('\n')[0]+"\n"+decoded.PixelWidth+" × "+decoded.PixelHeight+" px";
            }
            else
            {
                string? value=await Task.Run(()=>HistoryContent.Text(part));
                if(closed||!previewVisible||!ReferenceEquals(formats.SelectedItem,option))return;
                text.Text=value??"";
            }
        }
        catch(OperationCanceledException){}
        catch{if(!closed&&!cts.IsCancellationRequested&&ReferenceEquals(formats.SelectedItem,option))text.Text=T("Предпросмотр этого формата недоступен.","Preview unavailable for this format.");}
        finally{if(entered)renderGate.Release();if(renderWork==cts)renderWork=null;cts.Dispose();if(!closed)UpdateButtons();}
    }
    private void TogglePreview()
    {
        previewVisible=!previewVisible;
        detailsColumn.MinWidth=previewVisible?220:0;detailsColumn.Width=previewVisible?new GridLength(1,GridUnitType.Star):new GridLength(0);
        dividerColumn.Width=new GridLength(previewVisible?6:0);
        foreach(UIElement element in content.Children)if(Grid.GetColumn(element)>0)element.Visibility=previewVisible?Visibility.Visible:Visibility.Collapsed;
        togglePreview.Content=previewVisible?T("Скрыть просмотр","Hide preview"):T("Показать просмотр","Show preview");
        if(!previewVisible){previewWork?.Cancel();ResetPreview();}else _=LoadPreview();
    }
    private async Task Mutate(Action<HistoryStore> action)
    {
        if(busy||closed)return;busy=true;listWork?.Cancel();UpdateButtons();
        try{await Task.Run(()=>mutateHistory(action));}
        catch{if(!closed)MessageBox.Show(this,T("Не удалось изменить историю.","Could not change history."),Title);}
        finally{busy=false;if(!closed){await LoadList();UpdateButtons();}}
    }
    private void UpdateButtons()
    {
        var item=list.SelectedItem as Item;
        pin.IsEnabled=favorite.IsEnabled=delete.IsEnabled=!busy&&item!=null;
        clear.IsEnabled=clearAll.IsEnabled=!busy&&File.Exists(Db);
        pin.Content=item?.Entry.Pinned==true?T("Открепить","Unpin"):T("Закрепить","Pin");
        favorite.Content=item?.Entry.Favorite==true?T("Из избранного","Unfavorite"):T("В избранное","Favorite");
        saveImage.IsEnabled=!busy&&previewVisible&&bitmap!=null;
    }
    private async void ExportImage()
    {
        var value=bitmap;if(value==null)return;
        var dialog=new SaveFileDialog{Filter="PNG (*.png)|*.png",DefaultExt=".png",AddExtension=true,OverwritePrompt=true,FileName="clipboard.png"};
        if(dialog.ShowDialog(this)!=true)return;
        try{string path=dialog.FileName;await Task.Run(()=>{var encoder=new PngBitmapEncoder();encoder.Frames.Add(BitmapFrame.Create(value));using var stream=File.Create(path);encoder.Save(stream);});}
        catch{if(!closed)MessageBox.Show(this,T("Не удалось сохранить изображение.","Could not save image."),Title);}
    }
}
