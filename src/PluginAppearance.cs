using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;

namespace ClipboardPlugin;

internal static class PluginAppearance
{
    internal static Brush Brush(string value)=>(Brush)new BrushConverter().ConvertFromString(value)!;
    internal static void Apply(Window window)
    {
        window.Background=Brush("#111827");window.Foreground=Brush("#F1F5F9");window.FontFamily=new FontFamily("Segoe UI");window.FontSize=13;
        window.Icon=System.Windows.Media.Imaging.BitmapFrame.Create(new Uri("pack://application:,,,/Assets/clipboard.ico",UriKind.Absolute));
        // The dictionary is static application code, not clipboard or user-provided XAML.
        window.Resources.MergedDictionaries.Add((ResourceDictionary)XamlReader.Parse("""
            <ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
              <SolidColorBrush x:Key="{x:Static SystemColors.WindowBrushKey}" Color="#172334"/>
              <SolidColorBrush x:Key="{x:Static SystemColors.WindowTextBrushKey}" Color="#F1F5F9"/>
              <SolidColorBrush x:Key="{x:Static SystemColors.ControlBrushKey}" Color="#263449"/>
              <SolidColorBrush x:Key="{x:Static SystemColors.ControlTextBrushKey}" Color="#F1F5F9"/>
              <SolidColorBrush x:Key="{x:Static SystemColors.HighlightBrushKey}" Color="#345780"/>
              <SolidColorBrush x:Key="{x:Static SystemColors.HighlightTextBrushKey}" Color="#FFFFFF"/>
              <SolidColorBrush x:Key="{x:Static SystemColors.GrayTextBrushKey}" Color="#9CAEC5"/>
              <Style TargetType="Button">
                <Setter Property="Foreground" Value="#E7EDF6"/><Setter Property="Background" Value="#263449"/>
                <Setter Property="Padding" Value="12,7"/><Setter Property="BorderBrush" Value="#40536B"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Button">
                  <Border x:Name="bg" CornerRadius="5" Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="1" Padding="{TemplateBinding Padding}">
                    <ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center" RecognizesAccessKey="True"/>
                  </Border>
                  <ControlTemplate.Triggers>
                    <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bg" Property="Background" Value="#344761"/></Trigger>
                    <Trigger Property="IsPressed" Value="True"><Setter TargetName="bg" Property="Background" Value="#45638A"/></Trigger>
                    <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="bg" Property="BorderBrush" Value="#93C5FD"/></Trigger>
                    <Trigger Property="IsEnabled" Value="False"><Setter TargetName="bg" Property="Opacity" Value="0.43"/></Trigger>
                  </ControlTemplate.Triggers>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="TextBox">
                <Setter Property="Foreground" Value="#F1F5F9"/><Setter Property="Background" Value="#172334"/>
                <Setter Property="BorderBrush" Value="#40536B"/><Setter Property="CaretBrush" Value="#F1F5F9"/>
                <Setter Property="Padding" Value="7,5"/>
              </Style>
              <Style TargetType="ComboBox">
                <Setter Property="Foreground" Value="#F1F5F9"/><Setter Property="Background" Value="#263449"/>
                <Setter Property="BorderBrush" Value="#40536B"/><Setter Property="Padding" Value="6,4"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ComboBox">
                  <Grid>
                    <ToggleButton x:Name="toggle" Focusable="False" ClickMode="Press" IsChecked="{Binding IsDropDownOpen, Mode=TwoWay, RelativeSource={RelativeSource TemplatedParent}}">
                      <ToggleButton.Template><ControlTemplate TargetType="ToggleButton">
                        <Border Background="#263449" BorderBrush="#40536B" BorderThickness="1" CornerRadius="5">
                          <TextBlock Text="▾" HorizontalAlignment="Right" VerticalAlignment="Center" Margin="0,0,10,0" Foreground="#DCE7F5"/>
                        </Border>
                      </ControlTemplate></ToggleButton.Template>
                    </ToggleButton>
                    <ContentPresenter Content="{TemplateBinding SelectionBoxItem}" ContentTemplate="{TemplateBinding SelectionBoxItemTemplate}"
                        Margin="9,5,26,5" VerticalAlignment="Center" IsHitTestVisible="False"/>
                    <Popup x:Name="PART_Popup" Placement="Bottom" IsOpen="{TemplateBinding IsDropDownOpen}" AllowsTransparency="True" Focusable="False">
                      <Border Background="#172334" BorderBrush="#40536B" BorderThickness="1" MinWidth="{Binding ActualWidth, RelativeSource={RelativeSource TemplatedParent}}">
                        <ScrollViewer MaxHeight="300"><ItemsPresenter/></ScrollViewer>
                      </Border>
                    </Popup>
                  </Grid>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="ComboBoxItem">
                <Setter Property="Foreground" Value="#F1F5F9"/><Setter Property="Background" Value="#172334"/><Setter Property="Padding" Value="8,6"/>
                <Style.Triggers><Trigger Property="IsHighlighted" Value="True"><Setter Property="Background" Value="#345780"/></Trigger></Style.Triggers>
              </Style>
              <Style x:Key="ScrollPage" TargetType="RepeatButton">
                <Setter Property="Focusable" Value="False"/><Setter Property="IsTabStop" Value="False"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="RepeatButton"><Border Background="Transparent"/></ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style x:Key="ScrollThumb" TargetType="Thumb">
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="Thumb">
                  <Border x:Name="bar" Background="#536982" CornerRadius="4" Margin="2"/>
                  <ControlTemplate.Triggers><Trigger Property="IsMouseOver" Value="True"><Setter TargetName="bar" Property="Background" Value="#91ABC7"/></Trigger>
                    <Trigger Property="IsDragging" Value="True"><Setter TargetName="bar" Property="Background" Value="#93C5FD"/></Trigger></ControlTemplate.Triggers>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="ScrollBar">
                <Setter Property="Background" Value="#172334"/><Setter Property="Width" Value="12"/><Setter Property="MinWidth" Value="12"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ScrollBar">
                  <Border Background="{TemplateBinding Background}">
                    <Track x:Name="PART_Track" IsDirectionReversed="True" Orientation="Vertical">
                      <Track.DecreaseRepeatButton><RepeatButton Style="{StaticResource ScrollPage}" Command="ScrollBar.PageUpCommand"/></Track.DecreaseRepeatButton>
                      <Track.Thumb><Thumb Style="{StaticResource ScrollThumb}" MinHeight="18"/></Track.Thumb>
                      <Track.IncreaseRepeatButton><RepeatButton Style="{StaticResource ScrollPage}" Command="ScrollBar.PageDownCommand"/></Track.IncreaseRepeatButton>
                    </Track>
                  </Border>
                </ControlTemplate></Setter.Value></Setter>
                <Style.Triggers><Trigger Property="Orientation" Value="Horizontal">
                  <Setter Property="Width" Value="Auto"/><Setter Property="MinWidth" Value="0"/><Setter Property="Height" Value="12"/>
                  <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ScrollBar">
                    <Border Background="{TemplateBinding Background}">
                      <Track x:Name="PART_Track" Orientation="Horizontal">
                        <Track.DecreaseRepeatButton><RepeatButton Style="{StaticResource ScrollPage}" Command="ScrollBar.PageLeftCommand"/></Track.DecreaseRepeatButton>
                        <Track.Thumb><Thumb Style="{StaticResource ScrollThumb}" MinWidth="18"/></Track.Thumb>
                        <Track.IncreaseRepeatButton><RepeatButton Style="{StaticResource ScrollPage}" Command="ScrollBar.PageRightCommand"/></Track.IncreaseRepeatButton>
                      </Track>
                    </Border>
                  </ControlTemplate></Setter.Value></Setter>
                </Trigger></Style.Triggers>
              </Style>
              <Style TargetType="ContextMenu">
                <Setter Property="Background" Value="#172334"/><Setter Property="Foreground" Value="#E7EDF6"/>
                <Setter Property="BorderBrush" Value="#40536B"/><Setter Property="Padding" Value="4"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ContextMenu">
                  <Border Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="1" CornerRadius="5" Padding="{TemplateBinding Padding}">
                    <ItemsPresenter/>
                  </Border>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="MenuItem">
                <Setter Property="Foreground" Value="#E7EDF6"/><Setter Property="Padding" Value="10,7"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="MenuItem">
                  <Border x:Name="item" Background="Transparent" Padding="{TemplateBinding Padding}" CornerRadius="3"><ContentPresenter ContentSource="Header" RecognizesAccessKey="True"/></Border>
                  <ControlTemplate.Triggers>
                    <Trigger Property="IsHighlighted" Value="True"><Setter TargetName="item" Property="Background" Value="#345780"/></Trigger>
                    <Trigger Property="IsEnabled" Value="False"><Setter TargetName="item" Property="Opacity" Value="0.4"/></Trigger>
                  </ControlTemplate.Triggers>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="ListView">
                <Setter Property="Background" Value="#111827"/><Setter Property="Foreground" Value="#F1F5F9"/><Setter Property="BorderThickness" Value="0"/>
                <Setter Property="ScrollViewer.HorizontalScrollBarVisibility" Value="Disabled"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ListView">
                  <Border Background="{TemplateBinding Background}" BorderBrush="{TemplateBinding BorderBrush}" BorderThickness="{TemplateBinding BorderThickness}" Padding="{TemplateBinding Padding}">
                    <ScrollViewer Focusable="False" CanContentScroll="True" HorizontalScrollBarVisibility="Disabled" VerticalScrollBarVisibility="Auto"><ItemsPresenter/></ScrollViewer>
                  </Border>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="ListViewItem">
                <Setter Property="HorizontalContentAlignment" Value="Stretch"/><Setter Property="Foreground" Value="#F1F5F9"/>
                <Setter Property="Background" Value="#1C293A"/><Setter Property="Margin" Value="0,0,0,5"/>
                <Setter Property="Template"><Setter.Value><ControlTemplate TargetType="ListViewItem">
                  <Border x:Name="row" Background="{TemplateBinding Background}" BorderBrush="#314156" BorderThickness="1" CornerRadius="6" Padding="9,6">
                    <ContentPresenter HorizontalAlignment="Stretch"/>
                  </Border>
                  <ControlTemplate.Triggers>
                    <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="row" Property="Background" Value="#26394F"/></Trigger>
                    <Trigger Property="IsSelected" Value="True"><Setter TargetName="row" Property="Background" Value="#284360"/><Setter TargetName="row" Property="BorderBrush" Value="#719BCA"/></Trigger>
                    <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="row" Property="BorderBrush" Value="#93C5FD"/></Trigger>
                  </ControlTemplate.Triggers>
                </ControlTemplate></Setter.Value></Setter>
              </Style>
              <Style TargetType="CheckBox"><Setter Property="Foreground" Value="#E7EDF6"/><Setter Property="VerticalAlignment" Value="Center"/></Style>
            </ResourceDictionary>
            """));
    }
    private sealed record Placement(double X,double Y,double Width,double Height);
    internal static void Remember(Window window,string directory,string name)
    {
        string path=Path.Combine(directory,name+".window.json");
        try{
            if(File.Exists(path)&&new FileInfo(path).Length<4096&&JsonSerializer.Deserialize<Placement>(File.ReadAllText(path)) is { } p
                &&double.IsFinite(p.X)&&double.IsFinite(p.Y)&&double.IsFinite(p.Width)&&double.IsFinite(p.Height)
                &&p.Width>=window.MinWidth&&p.Height>=window.MinHeight&&p.Width<=SystemParameters.VirtualScreenWidth&&p.Height<=SystemParameters.VirtualScreenHeight
                &&p.X>=SystemParameters.VirtualScreenLeft&&p.Y>=SystemParameters.VirtualScreenTop
                &&p.X+p.Width<=SystemParameters.VirtualScreenLeft+SystemParameters.VirtualScreenWidth
                &&p.Y+p.Height<=SystemParameters.VirtualScreenTop+SystemParameters.VirtualScreenHeight)
            {window.WindowStartupLocation=WindowStartupLocation.Manual;window.Left=p.X;window.Top=p.Y;window.Width=p.Width;window.Height=p.Height;}
        }catch{}
        window.Closing+=(_,_)=>{
            try{
                var rect=window.RestoreBounds;
                if(rect.IsEmpty||!double.IsFinite(rect.X)||!double.IsFinite(rect.Y)||!double.IsFinite(rect.Width)||!double.IsFinite(rect.Height))return;
                Directory.CreateDirectory(directory);
                string temp=path+".tmp";File.WriteAllText(temp,JsonSerializer.Serialize(new Placement(rect.X,rect.Y,rect.Width,rect.Height)));
                File.Move(temp,path,true);
            }catch{}
        };
    }
}
